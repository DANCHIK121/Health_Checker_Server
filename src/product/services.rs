use serde_json::Value;

/// Получение продукта по штрихкоду.
pub async fn fetch_product(
    barcode: &str,
) -> Result<Value, String> {
    super::aggregator::aggregate(barcode).await
}

/// Поиск продуктов по названию.
pub async fn search_products_by_name(
    name: &str,
) -> Result<Value, String> {
    super::aggregator::search_by_name(name).await
}
