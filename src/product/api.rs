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


/// Handler для поиска продукта через агрегатор источников.
pub async fn search_product_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(request): Json<models::ProductSearchRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let request_id = Uuid::new_v4();
    let started = Instant::now();

    let barcode_input = request
        .barcode
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    let product_name = request
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    info!(
        request_id = %request_id,
        client = %addr,
        method = "POST",
        endpoint = "/api/product/search",
        raw_code_length = barcode_input.map(str::len).unwrap_or(0),
        has_name = product_name.is_some(),
        "Получен запрос на поиск продукта"
    );

    // Пока поиск по названию не подключён.
    let Some(raw_barcode) = barcode_input else {
        if let Some(name) = product_name {
            let mut result = services::search_products_by_name(name)
                .await
                .map_err(|error_message| {
                    error!(
                        request_id = %request_id,
                        error = %error_message,
                        "Ошибка поиска продукта по названию"
                    );
    
                    let details: Value = serde_json::from_str(&error_message)
                        .unwrap_or_else(|_| {
                            json!({ "message": error_message })
                        });
    
                    (
                        StatusCode::BAD_GATEWAY,
                        Json(json!({
                            "success": false,
                            "details": details,
                            "request_id": request_id.to_string()
                        })),
                    )
                })?;
    
            if let Some(object) = result.as_object_mut() {
                object.insert(
                    "request_id".to_string(),
                    json!(request_id.to_string()),
                );
            }
    
            info!(
                request_id = %request_id,
                elapsed_ms = started.elapsed().as_millis(),
                "Поиск по названию завершён"
            );
    
            return Ok(Json(result));
        }
    
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "success": false,
                "message": "Укажите штрихкод или название продукта",
                "request_id": request_id.to_string()
            })),
        ));
    };

    // Извлекаем GTIN.
    let barcode = match barcode::extract_gtin(raw_barcode) {
        Some(code) => code,

        None => {
            warn!(
                request_id = %request_id,
                client = %addr,
                "Не удалось извлечь корректный GTIN"
            );

            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "message": "Некорректный штрихкод",
                    "request_id": request_id.to_string()
                })),
            ));
        }
    };

    info!(
        request_id = %request_id,
        barcode = %barcode,
        "Запускаем агрегатор продуктов"
    );

    // Запрашиваем все подключённые источники.
    let mut result = match services::fetch_product(&barcode).await {
        Ok(product) => product,

        Err(error_message) => {
            let details: Value = serde_json::from_str(&error_message)
                .unwrap_or_else(|_| {
                    json!({
                        "message": error_message
                    })
                });

            let provider_status = details
                .get("provider_status")
                .cloned()
                .unwrap_or(Value::Null);

            // 404 возвращаем только тогда, когда каждый источник
            // явно сообщил, что продукт не найден.
            let all_not_found = provider_status
                .as_object()
                .map(|providers| {
                    !providers.is_empty()
                        && providers.values().all(|provider| {
                            let success = provider
                                .get("success")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);

                            let message = provider
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_lowercase();

                            !success
                                && (
                                    message.contains("не найден")
                                    || message.contains("not found")
                                    || message.contains("not_found")
                                )
                        })
                })
                .unwrap_or(false);

            let status = if all_not_found {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::BAD_GATEWAY
            };

            if status == StatusCode::NOT_FOUND {
                warn!(
                    request_id = %request_id,
                    barcode = %barcode,
                    provider_status = %provider_status,
                    "Продукт не найден ни в одном источнике"
                );
            } else {
                error!(
                    request_id = %request_id,
                    barcode = %barcode,
                    error = %error_message,
                    "Ошибка агрегатора продуктов"
                );
            }

            return Err((
                status,
                Json(json!({
                    "success": false,
                    "barcode": barcode,
                    "message": details
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Ошибка получения продукта"),
                    "provider_status": provider_status,
                    "request_id": request_id.to_string()
                })),
            ));
        }
    };

    // Агрегатор уже возвращает готовый JSON-объект.
    // Добавляем request_id непосредственно в него.
    if let Some(object) = result.as_object_mut() {
        object.insert(
            "request_id".to_string(),
            json!(request_id.to_string()),
        );
    }

    info!(
        request_id = %request_id,
        client = %addr,
        barcode = %barcode,
        elapsed_ms = started.elapsed().as_millis(),
        "Агрегатор успешно вернул продукт"
    );

    Ok(Json(result))
}
