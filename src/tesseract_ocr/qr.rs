// /// Извлекает GTIN из EAN-13, EAN-8, UPC-A,
// /// GTIN-14 или GS1 QR / DataMatrix.
// pub fn extract_gtin(raw: &str) -> Option<String> {
//     let value = raw.trim();

//     if value.is_empty() {
//         return None;
//     }

//     // GS1: AI (01) — GTIN из 14 цифр.
//     let normalized = value
//         .replace('\u{001D}', "")
//         .replace("]d2", "");

//     // Формат с разделителями: (01)04601234567890
//     if let Some(pos) = normalized.find("(01)") {
//         let start = pos + 4;
//         let candidate = normalized.get(start..start + 14)?;

//         if candidate.chars().all(|c| c.is_ascii_digit()) {
//             return Some(candidate.to_string());
//         }
//     }

//     // Формат без скобок: 0104601234567890
//     let bytes = normalized.as_bytes();

//     for i in 0..bytes.len().saturating_sub(15) {
//         if &bytes[i..i + 2] == b"01" {
//             let candidate = &normalized[i + 2..i + 16];

//             if candidate.chars().all(|c| c.is_ascii_digit()) {
//                 return Some(candidate.to_string());
//             }
//         }
//     }

//     // Обычные штрихкоды.
//     if matches!(value.len(), 8 | 12 | 13 | 14)
//         && value.chars().all(|c| c.is_ascii_digit())
//     {
//         return Some(value.to_string());
//     }

//     None
// }