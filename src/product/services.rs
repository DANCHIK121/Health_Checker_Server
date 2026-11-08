use serde_json::Value;

/// Получает информацию о продукте
pub async fn fetch_product(barcode: &str) -> Result<Value, String> {
    super::aggregator::aggregate(barcode).await
}
