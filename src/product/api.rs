use axum::{
    Json,
    http::StatusCode,
    extract::ConnectInfo,
    response::IntoResponse,
};
use std::{
    time::Instant,
    net::SocketAddr,
};
use uuid::Uuid;
use serde_json::{json, Value};
use tracing::{error, info, warn};

// Модули проекта
use crate::structs;
use super::{barcode, models, services};

/// Handler для приёма и сохранения информации о составе продукта.
pub async fn receive_composition_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(payload): Json<structs::ProductCompositionRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let request_id = Uuid::new_v4();
    let started = Instant::now();

    info!(
        request_id = %request_id,
        client = %addr,
        method = "POST",
        endpoint = "/api/product/composition",
        barcode = %payload.barcode,
        "Получен запрос на сохранение состава продукта"
    );

    if payload.barcode.trim().is_empty() {
        warn!(
            request_id = %request_id,
            client = %addr,
            "Получен пустой штрихкод"
        );

        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "status": "error",
                "message": "Штрихкод не указан",
                "request_id": request_id.to_string()
            })),
        ));
    }

    let additives_count = payload.additives_tags.len();

    tokio::fs::create_dir_all("./data/products")
        .await
        .map_err(|e| {
            error!(
                request_id = %request_id,
                error = %e,
                "Ошибка создания директории продуктов"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "status": "error",
                    "message": e.to_string(),
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    let safe_barcode: String = payload
        .barcode
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    if safe_barcode.is_empty() {
        warn!(
            request_id = %request_id,
            "После очистки штрихкод оказался пустым"
        );

        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "status": "error",
                "message": "Некорректный штрихкод",
                "request_id": request_id.to_string()
            })),
        ));
    }

    let filepath = format!(
        "./data/products/{}.json",
        safe_barcode
    );

    let serialized = serde_json::to_vec_pretty(&payload)
        .map_err(|e| {
            error!(
                request_id = %request_id,
                error = %e,
                "Ошибка сериализации состава продукта"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "status": "error",
                    "message": e.to_string(),
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    tokio::fs::write(&filepath, serialized)
        .await
        .map_err(|e| {
            error!(
                request_id = %request_id,
                filepath = %filepath,
                error = %e,
                "Ошибка сохранения состава продукта"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "status": "error",
                    "message": e.to_string(),
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    info!(
        request_id = %request_id,
        client = %addr,
        barcode = %safe_barcode,
        additives_count = additives_count,
        elapsed_ms = started.elapsed().as_millis(),
        "Состав продукта успешно сохранён"
    );

    Ok(Json(structs::ProductCompositionResponse {
        status: "success".to_string(),
        barcode: payload.barcode,
        message: "Состав продукта успешно получен".to_string(),
        additives_count,
    }))
}

/// Handler для поиска информации о продукте через Open Food Facts.
pub async fn search_product_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(request): Json<models::ProductSearchRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let request_id = Uuid::new_v4();
    let started = Instant::now();

    info!(
        request_id = %request_id,
        client = %addr,
        method = "POST",
        endpoint = "/api/product/search",
        raw_code_length = request.barcode.len(),
        "Получен запрос на поиск продукта"
    );

    // ==========================================
    // ИЗВЛЕЧЕНИЕ GTIN
    // ==========================================

    let barcode = barcode::extract_gtin(&request.barcode);

    let barcode = match barcode {
        Some(code) => {
            info!(
                request_id = %request_id,
                barcode = %code,
                "GTIN успешно извлечён"
            );

            code
        }
        None => {
            warn!(
                request_id = %request_id,
                client = %addr,
                "Не удалось извлечь GTIN из входящей строки"
            );

            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "error": "Некорректный штрихкод",
                    "request_id": request_id.to_string()
                })),
            ));
        }
    };

    // ==========================================
    // ЗАПРОС К OPEN FOOD FACTS
    // ==========================================

    info!(
        request_id = %request_id,
        barcode = %barcode,
        "Начинаем поиск продукта в Open Food Facts"
    );

    let product = services::fetch_product(&barcode)
        .await
        .map_err(|error_message| {
            let status = if error_message == "Продукт не найден" {
                warn!(
                    request_id = %request_id,
                    barcode = %barcode,
                    error = %error_message,
                    "Продукт отсутствует в Open Food Facts"
                );

                StatusCode::NOT_FOUND
            } else {
                error!(
                    request_id = %request_id,
                    barcode = %barcode,
                    error = %error_message,
                    "Ошибка получения продукта из Open Food Facts"
                );

                StatusCode::BAD_GATEWAY
            };

            (
                status,
                Json(json!({
                    "success": false,
                    "error": error_message,
                    "barcode": barcode,
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    // ==========================================
    // УСПЕШНЫЙ РЕЗУЛЬТАТ
    // ==========================================

    info!(
        request_id = %request_id,
        client = %addr,
        barcode = %barcode,
        elapsed_ms = started.elapsed().as_millis(),
        "Продукт успешно найден, возвращаем JSON"
    );

    Ok(Json(json!({
        "success": true,
        "barcode": barcode,
        "product": product,
        "request_id": request_id.to_string()
    })))
}
