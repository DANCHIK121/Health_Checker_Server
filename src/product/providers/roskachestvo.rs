
use reqwest::Client;
use serde_json::Value;

const BASE_URL: &str = "https://rskrf.ru/rest/1";

/// Проверяет, похож ли JSON-объект на карточку продукта.
fn is_product(value: &Value) -> bool {
    if !value.is_object() {
        return false;
    }

    [
        "id",
        "product_id",
        "productId",
        "barcode",
        "gtin",
        "ean",
        "name",
        "product_name",
        "productName",
        "title",
        "food_name",
    ]
    .iter()
    .any(|key| value.get(*key).is_some())
}

/// Рекурсивно ищет объект продукта внутри JSON.
fn find_product(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(map) => {
            // Сначала проверяем сам объект.
            if is_product(value) {
                return Some(value);
            }

            // Затем проверяем типичные контейнеры API.
            let containers = [
                "response",
                "product",
                "products",
                "items",
                "results",
                "data",
                "list",
            ];

            for key in containers {
                if let Some(child) = map.get(key) {
                    if let Some(product) = find_product(child) {
                        return Some(product);
                    }
                }
            }

            // Проверяем остальные вложенные поля.
            for child in map.values() {
                if let Some(product) = find_product(child) {
                    return Some(product);
                }
            }

            None
        }

        Value::Array(items) => {
            items.iter().find_map(find_product)
        }

        _ => None,
    }
}

/// Читает JSON-ответ HTTP.
async fn read_json_response(
    response: reqwest::Response,
    source: &str,
) -> Result<Value, String> {
    let status = response.status();

    let body = response
        .text()
        .await
        .map_err(|e| format!("{source}: response read error: {e}"))?;

    if !status.is_success() {
        return Err(format!(
            "{source}: HTTP {status}. Response: {body}"
        ));
    }

    serde_json::from_str(&body).map_err(|e| {
        format!(
            "{source}: JSON parse error: {e}. Response: {body}"
        )
    })
}

/// Поиск продукта по GTIN в Роскачестве.
pub async fn fetch(
    client: &Client,
    barcode: &str,
) -> Result<Value, String> {
    let response = client
        .get(format!("{BASE_URL}/search/barcode"))
        .query(&[("barcode", barcode)])
        .send()
        .await
        .map_err(|e| {
            format!("Roskachestvo request error: {e}")
        })?;

    let body = read_json_response(
        response,
        "Roskachestvo barcode search",
    )
    .await?;

    // Ищем карточку независимо от наличия поля ID.
    let product = find_product(&body)
        .ok_or_else(|| {
            format!(
                "Roskachestvo: product not found. \
                 Barcode: {barcode}. Response: {body}"
            )
        })?;

    Ok(product.clone())
}

/// Поиск продуктов по названию.
pub async fn search_by_name(
    client: &Client,
    name: &str,
    page: u32,
) -> Result<Value, String> {
    let name = name.trim();

    if name.is_empty() {
        return Err("Roskachestvo: пустое название".into());
    }

    let response = client
        .get(format!("{BASE_URL}/search/product"))
        .query(&[
            ("query", name),
            ("page", &page.to_string()),
        ])
        .send()
        .await
        .map_err(|e| {
            format!("Roskachestvo search error: {e}")
        })?;

    read_json_response(
        response,
        "Roskachestvo name search",
    )
    .await
}

/// Получение полной карточки товара по ID.
#[allow(dead_code)]
pub async fn fetch_details(
    client: &Client,
    product_id: u64,
) -> Result<Value, String> {
    let response = client
        .get(format!("{BASE_URL}/product/{product_id}/"))
        .send()
        .await
        .map_err(|e| {
            format!("Roskachestvo details error: {e}")
        })?;

    let body = read_json_response(
        response,
        "Roskachestvo product details",
    )
    .await?;

    Ok(body
        .get("response")
        .cloned()
        .unwrap_or(body))
}
