use std::path::Path;
use tesseract_rs::TesseractAPI;
use image::imageops::FilterType;
use image::GenericImageView;

pub fn recognize(file_path: &String) -> Result<String, Box<dyn std::error::Error>> {
    let image_path = file_path;
    
    if !Path::new(image_path).exists() {
        eprintln!("Ошибка: Файл '{}' не найден.", image_path);
        return Ok(String::new());
    }

    println!("Загрузка изображения...");
    let mut img = image::open(image_path)?;

    // --- Предобработка изображения ---
    // 1. Масштабирование (если изображение маленькое, увеличьте его)
    let (mut width, mut height) = img.dimensions();
    
    if width < 1000 || height < 1000 {
        img = img.resize(width * 2, height * 2, FilterType::Lanczos3);
        // Обновляем размеры после ресайза
        let new_dims = img.dimensions();
        width = new_dims.0;
        height = new_dims.1;
    }
    
    // 2. Повышение контраста и конвертация в градации серого
    let mut gray_img = img.to_luma8();
    for pixel in gray_img.pixels_mut() {
        let brightness = pixel[0];
        // Увеличиваем контраст: темное делаем темнее, светлое - светлее
        let new_brightness = if brightness > 128 {
            (brightness as f32 * 1.2).min(255.0) as u8
        } else {
            (brightness as f32 * 0.8).max(0.0) as u8
        };
        *pixel = image::Luma([new_brightness]);
    }

    // Берем финальные размеры уже у готового серого изображения
    let (final_width, final_height) = gray_img.dimensions();
    let raw_pixels = gray_img.into_raw();

    println!("Инициализация Tesseract...");
    let api = TesseractAPI::new();
    let tessdata_path = "./tessdata"; 
    
    // Указываем русский и английский языки
    api.init(tessdata_path, "rus+eng")?;

    // Настройки для повышения качества
    api.set_variable("tessedit_pageseg_mode", "3")?; // или "4", "6" в зависимости от документа
    
    // Ограничиваем алфавит (раскомментируйте, если нужен только русский текст)
    // api.set_variable("tessedit_char_whitelist", "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя0123456789 .,;:!?-\n")?;

    println!("Обработка изображения...");
    // Передаем финальные размеры, приведенные к i32
    api.set_image(&raw_pixels, final_width as i32, final_height as i32, 1, final_width as i32)?;

    let text = api.get_utf8_text()?;
    
    println!("\n--- РАСПОЗНАННЫЙ ТЕКСТ ---\n");
    println!("{}", text.trim());
    println!("--------------------------\n");

    Ok(text.trim().to_string())
}