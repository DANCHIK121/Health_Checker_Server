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
use serde_json::Value;
use tracing::{error, info, warn};

/// Handler для получения полного справочника добавок.
pub async fn get_additives_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let request_id = Uuid::new_v4();
    let started = Instant::now();

    let path = "./data/additives.json";

    info!(
        request_id = %request_id,
        client = %addr,
        method = "GET",
        endpoint = "/api/additives",
        "Получен запрос на получение справочника добавок"
    );

    let contents = tokio::fs::read(path)
        .await
        .map_err(|e| {
            error!(
                request_id = %request_id,
                client = %addr,
                error = %e,
                "Не удалось прочитать базу добавок"
            );

            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "База добавок ещё не загружена",
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    let size = contents.len();

    let taxonomy: Value = serde_json::from_slice(&contents)
        .map_err(|e| {
            error!(
                request_id = %request_id,
                client = %addr,
                error = %e,
                "Ошибка разбора JSON базы добавок"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "База добавок повреждена",
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    info!(
        request_id = %request_id,
        client = %addr,
        size_bytes = size,
        elapsed_ms = started.elapsed().as_millis(),
        "Справочник добавок успешно возвращён"
    );

    Ok(Json(taxonomy))
}

/// Handler для импорта добавок Open Food Facts.
pub async fn import_additives_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {
    let request_id = Uuid::new_v4();
    let started = Instant::now();

    const OFF_URL: &str =
        "https://static.openfoodfacts.org/data/taxonomies/additives.json";

    const STORAGE_DIR: &str = "./data";
    const STORAGE_FILE: &str = "./data/additives.json";

    info!(
        request_id = %request_id,
        client = %addr,
        method = "POST",
        endpoint = "/api/additives/import",
        "Начинаем импорт справочника Open Food Facts"
    );

    let client = reqwest::Client::builder()
        .user_agent("JarvisHealth/1.0")
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| {
            error!(
                request_id = %request_id,
                error = %e,
                "Ошибка создания HTTP-клиента"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "Не удалось создать HTTP-клиент",
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    info!(
        request_id = %request_id,
        url = OFF_URL,
        "Отправляем запрос к Open Food Facts"
    );

    let response = client
        .get(OFF_URL)
        .send()
        .await
        .map_err(|e| {
            error!(
                request_id = %request_id,
                error = %e,
                "Ошибка соединения с Open Food Facts"
            );

            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "Не удалось подключиться к Open Food Facts",
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    let off_status = response.status();

    info!(
        request_id = %request_id,
        off_status = %off_status,
        "Получен HTTP-ответ от Open Food Facts"
    );

    let response = response.error_for_status().map_err(|e| {
        error!(
            request_id = %request_id,
            error = %e,
            "Open Food Facts вернул ошибочный HTTP-статус"
        );

        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string(),
                "request_id": request_id.to_string()
            })),
        )
    })?;

    let bytes = response.bytes().await.map_err(|e| {
        error!(
            request_id = %request_id,
            error = %e,
            "Ошибка чтения ответа Open Food Facts"
        );

        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string(),
                "request_id": request_id.to_string()
            })),
        )
    })?;

    info!(
        request_id = %request_id,
        size_bytes = bytes.len(),
        "Данные справочника загружены"
    );

    let taxonomy: Value = serde_json::from_slice(&bytes).map_err(|e| {
        error!(
            request_id = %request_id,
            error = %e,
            "Open Food Facts вернул некорректный JSON"
        );

        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": "Некорректный JSON от Open Food Facts",
                "request_id": request_id.to_string()
            })),
        )
    })?;

    let count = taxonomy
        .as_object()
        .map(|obj| obj.len())
        .unwrap_or(0);

    if count == 0 {
        warn!(
            request_id = %request_id,
            "Полученный справочник пуст"
        );

        return Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": "Полученный справочник пуст",
                "request_id": request_id.to_string()
            })),
        ));
    }

    tokio::fs::create_dir_all(STORAGE_DIR)
        .await
        .map_err(|e| {
            error!(
                request_id = %request_id,
                error = %e,
                "Ошибка создания директории для справочника"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": e.to_string(),
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    let temp_file = format!(
        "./data/additives-{}.tmp",
        Uuid::new_v4()
    );

    tokio::fs::write(&temp_file, &bytes)
        .await
        .map_err(|e| {
            error!(
                request_id = %request_id,
                error = %e,
                "Ошибка записи временного файла"
            );

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": e.to_string(),
                    "request_id": request_id.to_string()
                })),
            )
        })?;

    if let Err(e) = tokio::fs::rename(&temp_file, STORAGE_FILE).await {
        let _ = tokio::fs::remove_file(&temp_file).await;

        error!(
            request_id = %request_id,
            error = %e,
            "Ошибка замены файла справочника"
        );

        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string(),
                "request_id": request_id.to_string()
            })),
        ));
    }

    let elapsed = started.elapsed().as_millis();

    info!(
        request_id = %request_id,
        imported = count,
        size_bytes = bytes.len(),
        elapsed_ms = elapsed,
        "Справочник Open Food Facts успешно импортирован"
    );

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "success",
            "source": "Open Food Facts",
            "imported": count,
            "size_bytes": bytes.len(),
            "elapsed_ms": elapsed,
            "request_id": request_id.to_string(),
            "message": "Справочник успешно обновлён"
        })),
    ))
}
