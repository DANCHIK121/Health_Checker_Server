use serde_json::Value;
use std::time::Duration;

/// Получает информацию о продукте из Open Food Facts.
pub async fn fetch_product(barcode: &str) -> Result<Value, String> {
    // Дополнительная защита перед отправкой запроса.
    if !super::barcode::is_valid_barcode(barcode) {
        return Err("Некорректный штрихкод".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("JarvisHealth/1.0")
        .build()
        .map_err(|e| format!("Ошибка создания HTTP-клиента: {}", e))?;

    let response = client
        .get(format!(
            "https://world.openfoodfacts.org/api/v2/product/{}.json",
            barcode
        ))
        .query(&[
            ("lc", "ru"),
            (
                "fields",
                "product_name,brands,ingredients_text,nutriscore_grade,nova_group,additives_tags",
            ),
        ])
        .send()
        .await
        .map_err(|e| format!("Ошибка соединения с Open Food Facts: {}", e))?;

    let data: Value = response
        .error_for_status()
        .map_err(|e| format!("Ошибка ответа Open Food Facts: {}", e))?
        .json()
        .await
        .map_err(|e| format!("Не удалось прочитать JSON: {}", e))?;

    if data["status"].as_i64() != Some(1) {
        return Err("Продукт не найден".to_string());
    }

    let product = data
        .get("product")
        .filter(|product| product.is_object())
        .cloned()
        .ok_or_else(|| "Данные продукта отсутствуют".to_string())?;

    Ok(product)
}
