
use reqwest::Client;
use serde_json::{json, Value};

const BARCODE_URL: &str = "https://perek.us/api/v1/foods/barcode";
const SEARCH_URL: &str = "https://perek.us/api/v1/foods/search";

fn get_api_key() -> Result<String, String> {
    let key = std::env::var("PEREK_API_KEY")
        .map_err(|_| "Не задан PEREK_API_KEY".to_string())?;

    if key.trim().is_empty() {
        return Err("PEREK_API_KEY пустой".into());
    }

    Ok(key)
}

/// Проверяем, есть ли искомый штрихкод в карточке.
fn has_barcode(food: &Value, barcode: &str) -> bool {
    if food.get("barcode").and_then(Value::as_str) == Some(barcode) {
        return true;
    }

    food.get("barcodes")
        .and_then(Value::as_array)
        .is_some_and(|codes| {
            codes.iter().any(|code| {
                code.as_str() == Some(barcode)
                    || code.get("ean").and_then(Value::as_str) == Some(barcode)
            })
        })
}

/// Прямой поиск по штрихкоду.
async fn fetch_by_barcode(
    client: &Client,
    barcode: &str,
    api_key: &str,
) -> Result<Value, String> {
    let response = client
        .get(format!("{BARCODE_URL}/{barcode}"))
        .header("X-Api-Key", api_key)
        .send()
        .await
        .map_err(|e| format!("Perek request: {e}"))?;

    let status = response.status();

    // ВАЖНО:
    // Perek может вернуть 404, но при этом сообщить название товара.
    if status == reqwest::StatusCode::NOT_FOUND {
        let data: Value = response
            .json()
            .await
            .unwrap_or(Value::Null);

        if let Some(product) = data.get("product") {
            // Если product — объект, сохраняем все полученные поля.
            if let Some(mut object) = product.as_object().cloned() {
                object
                    .entry("barcode".to_string())
                    .or_insert(json!(barcode));

                return Ok(Value::Object(object));
            }

            // Если product — строка, сохраняем её как название.
            if let Some(name) = product.as_str() {
                if !name.trim().is_empty() {
                    return Ok(json!({
                        "name": name,
                        "barcode": barcode,
                        "_perek_nutrition_missing": true
                    }));
                }
            }
        }

        return Err(format!(
            "Perek: HTTP 404, товар или КБЖУ не найдены. Ответ: {data}"
        ));
    }

    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("не указан");

        return Err(format!(
            "Perek: превышен лимит запросов. Retry-After: {retry_after}"
        ));
    }

    let response = response
        .error_for_status()
        .map_err(|e| format!("Perek HTTP: {e}"))?;

    response
        .json::<Value>()
        .await
        .map_err(|e| format!("Perek JSON: {e}"))
}

/// Резервный поиск по штрихкоду.
async fn search_by_barcode(
    client: &Client,
    barcode: &str,
    api_key: &str,
) -> Result<Value, String> {
    let response = client
        .get(SEARCH_URL)
        .header("X-Api-Key", api_key)
        .query(&[
            ("q", barcode),
            ("limit", "20"),
            ("full", "true"),
        ])
        .send()
        .await
        .map_err(|e| format!("Perek search request: {e}"))?;

    let response = response
        .error_for_status()
        .map_err(|e| format!("Perek search HTTP: {e}"))?;

    let data: Value = response
        .json()
        .await
        .map_err(|e| format!("Perek search JSON: {e}"))?;

    let foods = data
        .get("foods")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("Perek: неожиданный ответ поиска: {data}"))?;

    for food in foods {
        if has_barcode(food, barcode) {
            return Ok(food.clone());
        }
    }

    Err(format!(
        "Perek: точное совпадение штрихкода {barcode} не найдено. Ответ: {data}"
    ))
}

/// Основная функция получения продукта.
pub async fn fetch(
    client: &Client,
    barcode: &str,
) -> Result<Value, String> {
    let api_key = get_api_key()?;

    match fetch_by_barcode(client, barcode, &api_key).await {
        // Сюда попадёт и карточка товара без КБЖУ,
        // если Perek вернул её в поле product при HTTP 404.
        Ok(product) => Ok(product),

        Err(barcode_error) => {
            match search_by_barcode(client, barcode, &api_key).await {
                Ok(product) => Ok(product),

                Err(search_error) => Err(format!(
                    "{barcode_error}; резервный поиск: {search_error}"
                )),
            }
        }
    }
}

/// Поиск продуктов по названию.
pub async fn search_by_name(
    client: &Client,
    name: &str,
    limit: u32,
) -> Result<Vec<Value>, String> {
    let name = name.trim();

    if name.is_empty() {
        return Err("Perek: пустое название".into());
    }

    let api_key = get_api_key()?;

    let response = client
        .get(SEARCH_URL)
        .header("X-Api-Key", api_key)
        .query(&[
            ("q", name),
            ("limit", &limit.to_string()),
            ("full", "true"),
            ("market", "ru"),
            ("type", "food"),
        ])
        .send()
        .await
        .map_err(|e| format!("Perek search request: {e}"))?;

    let response = response
        .error_for_status()
        .map_err(|e| format!("Perek search HTTP: {e}"))?;

    let data: Value = response
        .json()
        .await
        .map_err(|e| format!("Perek search JSON: {e}"))?;

    let foods = data
        .get("foods")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            format!("Perek: неожиданный ответ поиска: {data}")
        })?;

    Ok(foods.clone())
}
