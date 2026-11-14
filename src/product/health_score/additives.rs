use serde_json::Value;

/// Анализирует пищевые добавки.
///
/// Само наличие E-номера не означает опасность.
/// Для оценки нужны проверенные сведения о конкретном веществе,
/// дозировке и условиях применения.
pub fn assess(product: &Value) -> (Option<u8>, bool, String) {
    let Some(items) = product
        .get("additives")
        .and_then(Value::as_array)
    else {
        return (
            None,
            false,
            "Данные о пищевых добавках отсутствуют".into(),
        );
    };

    if items.is_empty() {
        return (
            None,
            false,
            "Список добавок пуст; это не доказывает их отсутствие".into(),
        );
    }

    let names: Vec<String> = items
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();

    (
        None,
        true,
        format!(
            "Обнаружено добавок: {}. Автоматический штраф не применяется без проверенного реестра безопасности",
            names.len()
        ),
    )
}
