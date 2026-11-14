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

    let api_status = data
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("");
    
    if api_status.starts_with("failure") {
        return Err(format!(
            "Open Food Facts: {}",
            data.get("errors")
                .unwrap_or(&Value::Null)
        ));
    }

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

/// Полнотекстовый поиск продуктов по названию.
pub async fn search_by_name(
    client: &Client,
    name: &str,
    page_size: u32,
) -> Result<Vec<Value>, String> {
    let name = name.trim();

    if name.is_empty() {
        return Err("Open Food Facts: пустое название".into());
    }

    let response = client
        .get("https://world.openfoodfacts.org/cgi/search.pl")
        .query(&[
            ("search_terms", name),
            ("search_simple", "1"),
            ("action", "process"),
            ("json", "1"),
            ("page_size", &page_size.to_string()),
            ("fields", concat!(
                "code,product_type,product_name,product_name_ru,",
                "brands,image_url,ingredients_text,ingredients_text_ru,",
                "additives_tags,allergens_tags,nutriments,",
                "nova_group,nutriscore_grade,",
                "categories_tags,countries_tags"
            )),
            ("lc", "ru"),
        ])
        .send()
        .await
        .map_err(|e| format!("Open Food Facts search: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Open Food Facts search HTTP: {e}"))?;

    let data: Value = response
        .json()
        .await
        .map_err(|e| format!("Open Food Facts search JSON: {e}"))?;

    let products = data
        .get("products")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            format!("Open Food Facts: неожиданный ответ поиска: {data}")
        })?;

    // Не пропускаем явно не пищевые товары.
    let products = products
        .iter()
        .filter(|product| {
            product
                .get("product_type")
                .and_then(Value::as_str)
                .map(|kind| kind.eq_ignore_ascii_case("food"))
                .unwrap_or(true)
        })
        .cloned()
        .collect();

    Ok(products)
}
