/// Проверяет контрольную цифру GTIN.
fn has_valid_checksum(code: &str) -> bool {
    if !matches!(code.len(), 8 | 12 | 13 | 14)
        || !code.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }

    let digits: Vec<u32> = code
        .bytes()
        .map(|b| (b - b'0') as u32)
        .collect();

    let check_digit = digits[digits.len() - 1];

    let sum: u32 = digits[..digits.len() - 1]
        .iter()
        .rev()
        .enumerate()
        .map(|(index, digit)| {
            digit * if index % 2 == 0 { 3 } else { 1 }
        })
        .sum();

    (10 - sum % 10) % 10 == check_digit
}

/// Проверяет допустимость штрихкода.
pub fn is_valid_barcode(barcode: &str) -> bool {
    has_valid_checksum(barcode.trim())
}

/// Проверяет и возвращает GTIN-14 из GS1 AI (01).
fn extract_gs1_gtin(input: &str) -> Option<String> {
    let input = input
        .strip_prefix("]d2")
        .unwrap_or(input)
        .trim();

    // Формат: (01)04601234567890
    if let Some(pos) = input.find("(01)") {
        let start = pos + 4;
        let candidate = input.get(start..start + 14)?;

        if has_valid_checksum(candidate) {
            return Some(candidate.to_string());
        }
    }

    // Формат без скобок: 0104601234567890
    // AI 01 должен находиться в начале GS1-данных.
    if let Some(data) = input.strip_prefix("01") {
        let candidate = data.get(..14)?;

        if has_valid_checksum(candidate) {
            return Some(candidate.to_string());
        }
    }

    None
}

/// Извлекает GTIN из обычного штрихкода или GS1 QR/DataMatrix.
pub fn extract_gtin(raw: &str) -> Option<String> {
    let value = raw.trim();

    if value.is_empty() {
        return None;
    }

    // Сначала пробуем распознать GS1.
    if let Some(gtin) = extract_gs1_gtin(value) {
        return Some(gtin);
    }

    // Обычный EAN-8, UPC-A, EAN-13 или GTIN-14.
    if has_valid_checksum(value) {
        return Some(value.to_string());
    }

    None
}
