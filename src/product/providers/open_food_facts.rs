use reqwest::Client;
use serde_json::Value;

const BASE_URL: &str = "https://world.openfoodfacts.org/api/v3/product";

/// Собирает данные о продукте с OFF
pub async fn fetch(
    client: &Client,
    barcode: &str,
) -> Result<Value, String> {
    let response = client
        .get(format!("{BASE_URL}/{barcode}"))
        .query(&[
            (
                "fields",
                concat!(
                    "code,product_name,product_name_ru,brands,",
                    "image_url,ingredients_text,ingredients_text_ru,",
                    "ingredients,additives_tags,allergens_tags,",
                    "nutriments,nutriscore_grade,nova_group,",
                    "categories_tags,countries_tags"
                ),
            ),
            ("lc", "ru"),
        ])
        .send()
        .await
        .map_err(|e| format!("Open Food Facts: {e}"))?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("Продукт не найден".into());
    }

    let response = response
        .error_for_status()
        .map_err(|e| format!("Open Food Facts HTTP: {e}"))?;

    let data: Value = response
        .json()
        .await
        .map_err(|e| format!("Open Food Facts JSON: {e}"))?;

    let product = data
        .get("product")
        .filter(|value| value.is_object())
        .cloned()
        .ok_or_else(|| "Продукт отсутствует в Open Food Facts".to_string())?;

    if product.as_object().is_some_and(|p| p.is_empty()) {
        return Err("Продукт не найден".into());
    }

    Ok(product)
}