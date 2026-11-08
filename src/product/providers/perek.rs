use reqwest::Client;
use serde_json::Value;

const BASE_URL: &str = "https://perek.us/api/v1/foods/barcode";

/// Собирает данные о продукте с PEREK
pub async fn fetch(
    client: &Client,
    barcode: &str,
) -> Result<Value, String> {
    let api_key = std::env::var("PEREK_API_KEY")
        .map_err(|_| "Не задан PEREK_API_KEY".to_string())?;

    if api_key.trim().is_empty() {
        return Err("PEREK_API_KEY пустой".into());
    }

    let response = client
        .get(format!("{BASE_URL}/{barcode}"))
        .header("X-Api-Key", api_key)
        .send()
        .await
        .map_err(|e| format!("Perek.us: {e}"))?;

    let status = response.status();

    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("Продукт не найден в Perek.us".into());
    }

    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("не указан");

        return Err(format!(
            "Превышен лимит Perek.us. Retry-After: {retry_after}"
        ));
    }

    let response = response
        .error_for_status()
        .map_err(|e| format!("Perek.us HTTP: {e}"))?;

    response
        .json::<Value>()
        .await
        .map_err(|e| format!("Perek.us JSON: {e}"))
}