use std::f32::consts::PI;
use leptess::{LepTess, Variable};
use image::{DynamicImage, GrayImage, Luma, imageops};
use imageproc::geometric_transformations::{rotate_about_center, Interpolation};
use rxing::{BarcodeFormat, helpers::detect_multiple_in_luma};

/// Вспомогательная функция: нормализация размера
fn normalize_size(img: GrayImage) -> GrayImage {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 { return img; }
    const MIN_W: u32 = 1500;
    const MAX_W: u32 = 3000;

    let target_w = if w < MIN_W { MIN_W }
                   else if w > MAX_W { MAX_W }
                   else { return img };
    let scale = target_w as f32 / w as f32;
    imageops::resize(&img, target_w, (h as f32 * scale) as u32, imageops::FilterType::Lanczos3)
}

/// Определение угла наклона
fn estimate_skew_angle(img: &GrayImage) -> f32 {
    if img.width() == 0 || img.height() == 0 { return 0.0; }
    let new_h = ((img.height() as f64) * 400.0 / img.width() as f64).max(1.0) as u32;
    let small = imageops::resize(img, 400, new_h, imageops::FilterType::Nearest);

    let score = |angle: f32| -> f64 {
        let rotated = rotate_about_center(&small, angle, Interpolation::Nearest, Luma([255]));
        let mut rows = vec![0u32; rotated.height() as usize];
        for y in 0..rotated.height() {
            for x in 0..rotated.width() {
                if rotated.get_pixel(x, y)[0] < 128 { rows[y as usize] += 1; }
            }
        }
        let mean = rows.iter().map(|&v| v as f64).sum::<f64>() / rows.len() as f64;
        rows.iter().map(|&v| (v as f64 - mean).powi(2)).sum::<f64>() / rows.len() as f64
    };

    let mut best_deg = 0.0f32;
    let mut best_v = -1.0f64;
    for deg in -15..=15 {
        let v = score(deg as f32 * PI / 180.0);
        if v > best_v { best_v = v; best_deg = deg as f32; }
    }
    for i in -10..=10 {
        let deg = best_deg + i as f32 * 0.1;
        let v = score(deg * PI / 180.0);
        if v > best_v { best_v = v; best_deg = deg; }
    }
    best_deg * PI / 180.0
}

/// Растяжение контраста
fn smart_contrast_stretch(img: &GrayImage) -> GrayImage {
    let mut hist = [0u32; 256];
    for p in img.pixels() { hist[p[0] as usize] += 1; }
    let total = (img.width() * img.height()) as u32;
    let thresh = (total / 100 * 2).max(1);

    let mut min_val = 0u8; let mut acc = 0;
    for i in 0..256 { acc += hist[i]; if acc > thresh { min_val = i as u8; break; } }
    let mut max_val = 255u8; acc = 0;
    for i in (0..256).rev() { acc += hist[i]; if acc > thresh { max_val = i as u8; break; } }

    let mut out = img.clone();
    let range = (max_val as f32) - (min_val as f32);
    if range > 0.0 {
        for p in out.pixels_mut() {
            p[0] = (((p[0] as f32) - min_val as f32) / range * 255.0)
                .clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Сканирование QR / DataMatrix кодов на изображении
fn scan_qr_code(img: &DynamicImage) -> Option<String> {
    let luma = img.to_luma8();
    let (width, height) = luma.dimensions();
    
    match detect_multiple_in_luma(luma.into_raw(), width, height) {
        Ok(results) => {
            for result in results {
                match result.getBarcodeFormat() {
                    BarcodeFormat::QR_CODE | BarcodeFormat::DATA_MATRIX => {
                        return Some(result.getText().to_string());
                    }
                    _ => {}
                }
            }
        }
        Err(_) => {}
    }
    None
}

/// Главная функция распознавания
pub fn recognize(file_path: &String) -> Result<String, Box<dyn std::error::Error>> {
    // 1. Загружаем изображение
    let img = image::open(file_path).map_err(|e| format!("Не удалось открыть файл: {}", e))?;

    // 2. Пытаемся найти и отсканировать QR/DataMatrix
    if let Some(qr_data) = scan_qr_code(&img) {
        // Если нашли код — сразу возвращаем его содержимое
        return Ok(qr_data);
    }

    // 3. Если кода нет — запускаем OCR
    let tessdata_path = Some("./tessdata");
    let mut lt = LepTess::new(tessdata_path, "rus+eng")
        .map_err(|e| format!("Не удалось загрузить язык: {}", e))?;

    // Обработка картинки для OCR
    let mut processed = normalize_size(img.to_luma8());
    let angle = estimate_skew_angle(&processed);
    
    if angle.abs() > 0.001 {
        processed = rotate_about_center(&processed, angle, Interpolation::Bilinear, Luma([255]));
    }
    
    processed = smart_contrast_stretch(&processed);

    let temp_path = "./temp/temp_processed.png";

    if let Some(parent) = std::path::Path::new(temp_path).parent() {
        std::fs::create_dir_all(parent)?;
    }
    
    processed.save(temp_path).map_err(|e| format!("Ошибка сохранения: {}", e))?;

    lt.set_image(temp_path).map_err(|e| format!("Ошибка загрузки в Tesseract: {}", e))?;

    // PSM 6 (единый блок текста) лучше подходит для этикеток, чем 3
    lt.set_variable(Variable::TesseditPagesegMode, "6").unwrap(); 
    lt.set_source_resolution(300);
    lt.set_variable(Variable::TesseditWriteImages, "0").unwrap(); 

    match lt.get_utf8_text() {
        Ok(text) => Ok(text.trim().to_string()),
        Err(e) => Err(format!("Ошибка OCR: {}", e).into())
    }
}