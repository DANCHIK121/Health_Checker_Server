use serde_json::Value;

/// Проверяет состав на наличие явно обозначенных
/// частично гидрогенизированных масел и жиров.
///
/// Это не полноценная токсикологическая экспертиза состава.
pub fn calculate(product: &Value) -> Option<(u8, u8, String)> {
    let text = product
        .get("ingredients")?
        .as_str()?
        .to_lowercase();

    if text.trim().is_empty() {
        return None;
    }

    let markers = [
        "partially hydrogenated",
        "частично гидрогенизирован",
        "частично гидрогенизированное",
    ];

    let found: Vec<&str> = markers
        .iter()
        .copied()
        .filter(|marker| text.contains(marker))
        .collect();

    let score = if found.is_empty() {
        0
    } else {
        100
    };

    let note = if found.is_empty() {
        "В составе не обнаружены явно обозначенные частично гидрогенизированные жиры".to_string()
    } else {
        "В составе указаны частично гидрогенизированные жиры; требуется проверка маркировки и содержания трансжиров".to_string()
    };

    Some((score, 15, note))
}