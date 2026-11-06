use image::DynamicImage;
use rxing::{BarcodeFormat, helpers::detect_multiple_in_luma};
use std::time::Duration;

/// Сканирует изображение и ищет QR / DataMatrix коды
pub fn scan_qr_code(img: &DynamicImage) -> Option<String> {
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

/// Извлекает GTIN (штрихкод) из строки Честного Знака.
/// Формат маркировки: 01<GTIN_14_цифр>21<Серийный_номер>
fn extract_gtin(qr_data: &str) -> Option<String> {
    // Ищем идентификатор применения 01 (GTIN)
    if let Some(pos) = qr_data.find("01") {
        let start = pos + 2;
        if start + 14 <= qr_data.len() {
            let gtin = &qr_data[start..start + 14];
            if gtin.chars().all(|c| c.is_ascii_digit()) {
                return Some(gtin.to_string());
            }
        }
    }
    
    // Если это просто обычный штрихкод EAN-13 (13 цифр) или GTIN-14 без префикса
    if (qr_data.len() == 13 || qr_data.len() == 14) && qr_data.chars().all(|c| c.is_ascii_digit()) {
        return Some(qr_data.to_string());
    }

    None
}

/// Запрашивает состав из открытой базы Open Food Facts
fn fetch_ingredients_from_off(gtin: &str) -> Option<String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;

    // lc=ru просит API отдавать состав на русском языке, если он есть
    let url = format!("https://world.openfoodfacts.org/api/v2/product/{}.json?lc=ru", gtin);

    let resp = client.get(&url)
        .header("User-Agent", "HealthCheckerApp/1.0 (Rust)")
        .send()
        .ok()?;

    if resp.status().is_success() {
        let json: serde_json::Value = resp.json().ok()?;
        
        let is_found = json["status"].as_i64() == Some(1) || json["status"].as_str() == Some("success");
        
        if is_found {
            if let Some(ing) = json["product"]["ingredients_text"].as_str() {
                let cleaned = ing.trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

/// Полный цикл обработки QR-кода: сканирование -> извлечение GTIN -> запрос состава.
/// Возвращает `Some(текст)` если QR найден (даже если состав не найден в базе).
/// Возвращает `None`, если QR на изображении нет.
pub fn process_qr_code(img: &DynamicImage) -> Option<String> {
    if let Some(qr_data) = scan_qr_code(img) {
        if let Some(gtin) = extract_gtin(&qr_data) {
            if let Some(ingredients) = fetch_ingredients_from_off(&gtin) {
                return Some(format!("[Данные из базы по коду {}]\nСостав: {}", gtin, ingredients));
            }
        }
        // Если состав в базе не нашли, возвращаем хотя бы сам код
        return Some(format!("[Считан QR-код]\n{}", qr_data));
    }
    None
}