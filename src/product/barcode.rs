/// Проверяет, содержит ли строка допустимый штрихкод.
#[allow(dead_code)]
pub fn is_valid_barcode(barcode: &str) -> bool {
    let barcode = barcode.trim();

    barcode.chars().all(|c| c.is_ascii_digit())
        && matches!(barcode.len(), 8 | 12 | 13 | 14)
}

/// Извлекает штрихкод из входящей строки.
///
/// Поддерживает:
/// - EAN-8
/// - UPC-A
/// - EAN-13
/// - GTIN-14
/// - GS1 с идентификатором (01)
#[allow(dead_code)]
pub fn extract_barcode(input: &str) -> Option<String> {
    let input = input.trim();

    // GS1: (01) + GTIN-14
    if let Some(position) = input.find("(01)") {
        let value = &input[position + 4..];

        let digits: String = value
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();

        if digits.len() == 14 {
            return Some(normalize_barcode(&digits));
        }
    }

    // Обычный штрихкод или URL с цифрами
    let digits: String = input
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();

    // Проверяем длину
    if is_valid_barcode(&digits) {
        return Some(normalize_barcode(&digits));
    }

    None
}

/// Нормализует GTIN-14.
///
/// Убирает ведущий ноль, если он используется
/// для представления EAN-13.
pub fn normalize_barcode(barcode: &str) -> String {
    if barcode.len() == 14 && barcode.starts_with('0') {
        barcode[1..].to_string()
    } else {
        barcode.to_string()
    }
}
