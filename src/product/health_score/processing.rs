use serde_json::Value;

/// Рассчитывает оценку степени промышленной обработки NOVA.
///
/// NOVA 1 — минимальная обработка.
/// NOVA 2 — обработанные кулинарные ингредиенты.
/// NOVA 3 — обработанные продукты.
/// NOVA 4 — ультрапереработанные продукты.
pub fn calculate(product: &Value) -> Option<(u8, u8, String)> {
    let value = product.get("nova_group")?;

    let nova = value
        .as_u64()
        .or_else(|| {
            value.as_str()?.parse::<u64>().ok()
        })?;

    let score = match nova {
        1 => 0,
        2 => 20,
        3 => 55,
        4 => 100,
        _ => return None,
    };

    Some((
        score,
        20,
        format!("Группа NOVA {nova}"),
    ))
}
