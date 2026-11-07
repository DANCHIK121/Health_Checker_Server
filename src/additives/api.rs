use axum::{
    Json,
    http::StatusCode,
    response::IntoResponse,
};
use uuid::Uuid;
use serde_json::Value;
use tracing::{info, error};


/// Handler для получения полного справочника добавок
pub async fn get_additives_handler(
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {

    let path = "./data/additives.json";

    let contents = tokio::fs::read(path)
        .await
        .map_err(|e| {
            error!("Ошибка чтения базы добавок: {}", e);

            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "База добавок ещё не загружена"
                })),
            )
        })?;

    let taxonomy: Value = serde_json::from_slice(&contents)
        .map_err(|e| {
            error!("Ошибка разбора базы: {}", e);

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "База добавок повреждена"
                })),
            )
        })?;

    Ok(Json(taxonomy))
}

/// Handler для импорта добавок Open Food Facts
pub async fn import_additives_handler(
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {

    const OFF_URL: &str =
        "https://static.openfoodfacts.org/data/taxonomies/additives.json";

    const STORAGE_DIR: &str = "./data";
    const STORAGE_FILE: &str = "./data/additives.json";

    info!("Начинаем загрузку справочника OFF");

    let client = reqwest::Client::builder()
        .user_agent("JarvisHealth/1.0")
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| {
            error!("Ошибка HTTP-клиента: {}", e);

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": e.to_string()
                })),
            )
        })?;

    // Загружаем справочник
    let response = client.get(OFF_URL)
        .send()
        .await
        .map_err(|e| {
            error!("Ошибка загрузки OFF: {}", e);

            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "status": "error",
                    "message": "Не удалось подключиться к Open Food Facts"
                })),
            )
        })?;

    let response = response.error_for_status().map_err(|e| {
        error!("HTTP ошибка OFF: {}", e);

        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string()
            })),
        )
    })?;

    let bytes = response.bytes().await.map_err(|e| {
        error!("Ошибка чтения JSON: {}", e);

        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string()
            })),
        )
    })?;

    // Проверяем структуру JSON
    let taxonomy: Value = serde_json::from_slice(&bytes).map_err(|e| {
        error!("Некорректный JSON: {}", e);

        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": "Некорректный JSON от OFF"
            })),
        )
    })?;

    let count = taxonomy.as_object()
        .map(|obj| obj.len())
        .unwrap_or(0);

    if count == 0 {
        return Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "status": "error",
                "message": "Полученный справочник пуст"
            })),
        ));
    }

    // Создаём папку
    tokio::fs::create_dir_all(STORAGE_DIR)
        .await
        .map_err(|e| {
            error!("Ошибка создания папки: {}", e);

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": e.to_string()
                })),
            )
        })?;

    // Сохраняем во временный файл
    let temp_file = format!(
        "./data/additives-{}.tmp",
        Uuid::new_v4()
    );

    tokio::fs::write(&temp_file, &bytes)
        .await
        .map_err(|e| {
            error!("Ошибка записи файла: {}", e);

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": e.to_string()
                })),
            )
        })?;

    // Заменяем старую базу
    if let Err(e) = tokio::fs::rename(&temp_file, STORAGE_FILE).await {
        let _ = tokio::fs::remove_file(&temp_file).await;

        error!("Ошибка обновления базы: {}", e);

        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "status": "error",
                "message": e.to_string()
            })),
        ));
    }

    info!("Справочник OFF сохранён. Записей верхнего уровня: {}", count);

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "success",
            "source": "Open Food Facts",
            "imported": count,
            "size_bytes": bytes.len(),
            "message": "Справочник успешно обновлён"
        })),
    ))
}
