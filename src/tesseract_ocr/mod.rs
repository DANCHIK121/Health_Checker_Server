pub mod qr;
pub mod ocr;

// /// Главная функция распознавания (QR -> OCR)
// pub fn recognize(file_path: &String) -> Result<String, Box<dyn std::error::Error>> {
//     // 1. Загружаем изображение один раз
//     let img = image::open(file_path).map_err(|e| format!("Не удалось открыть файл: {}", e))?;

//     // 2. Пытаемся найти и отсканировать QR/DataMatrix
//     if let Some(qr_data) = qr::process_qr_code(&img) {
//         return Ok(qr_data);
//     }
//     Ok("".to_string())

//     // 3. Если кода нет — передаем уже загруженную картинку в OCR
//     // ocr::recognize_ocr(img)
// }