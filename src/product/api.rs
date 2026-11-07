use axum::{
    Json,
    http::StatusCode,
    extract::ConnectInfo,
    response::IntoResponse,
};
use tracing::info;
use std::net::SocketAddr;
use serde_json::{json, Value};

// Файлы проекта
use crate::structs;
use crate::product::models;

/// Handler для приёма и сохранения информации о составе продукта
pub async fn receive_composition_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(payload): Json<structs::ProductCompositionRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {

    info!(
        "Получен состав продукта от {}: {}",
        addr,
        payload.barcode
    );

    if payload.barcode.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "status": "error",
                "message": "Штрихкод не указан"
            })),
        ));
    }

    let additives_count = payload.additives_tags.len();

    // Сохраняем полученный состав
    tokio::fs::create_dir_all("./data/products")
        .await
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string()
            })),
        ))?;

    let safe_barcode: String = payload.barcode
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    let filepath = format!(
        "./data/products/{}.json",
        safe_barcode
    );

    let json = serde_json::to_vec_pretty(&payload)
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string()
            })),
        ))?;

    tokio::fs::write(&filepath, json)
        .await
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string()
            })),
        ))?;

    info!(
        "Состав продукта {} сохранён. Добавок: {}",
        safe_barcode,
        additives_count
    );

    Ok(Json(structs::ProductCompositionResponse {
        status: "success".to_string(),
        barcode: payload.barcode,
        message: "Состав продукта успешно получен".to_string(),
        additives_count,
    }))
}

/// Handler для поиска информации о продукте по штрихкоду
/// через API Open Food Facts.
pub async fn search_product_handler(
    Json(request): Json<models::ProductSearchRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {

    // Проверяем штрихкод
    let barcode = request.barcode.trim();

    if barcode.is_empty()
        || !barcode.chars().all(|c| c.is_ascii_digit())
        || !(8..=14).contains(&barcode.len())
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "Некорректный штрихкод"
            })),
        ));
    }

    // Формируем URL Open Food Facts
    let url = format!(
        "https://world.openfoodfacts.org/api/v3/product/{}.json?fields=product_name,brands,ingredients_text,nutriscore_grade,nova_group,additives_tags",
        barcode
    );

    // Отправляем запрос
    let response = match reqwest::get(&url).await {
        Ok(response) => response,
        Err(error) => {
            return Err((
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "error": "Не удалось подключиться к Open Food Facts",
                    "details": error.to_string()
                })),
            ));
        }
    };

    // Проверяем HTTP-статус
    let response = match response.error_for_status() {
        Ok(response) => response,
        Err(error) => {
            return Err((
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "error": "Open Food Facts вернул ошибку",
                    "details": error.to_string()
                })),
            ));
        }
    };

    // Получаем JSON
    let data: Value = match response.json().await {
        Ok(data) => data,
        Err(error) => {
            return Err((
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "error": "Не удалось обработать ответ Open Food Facts",
                    "details": error.to_string()
                })),
            ));
        }
    };

    // Проверяем, найден ли продукт
    if data["status"].as_i64() != Some(1) {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "Продукт не найден",
                "barcode": barcode
            })),
        ));
    }

    // Возвращаем полученную информацию
    Ok(Json(data))
}
