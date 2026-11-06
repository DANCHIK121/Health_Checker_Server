
use std::net::SocketAddr;
use std::path::Path;

use axum::{
    extract::{ConnectInfo, Multipart},
    http::StatusCode,
    response::IntoResponse,
    Json,
};

use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use tracing::{error, info, warn};
use uuid::Uuid;

use serde_json::Value;

use crate::structs;
use crate::tesseract_ocr;

/// Handler для проверки работоспособности
pub async fn health_handler() -> impl IntoResponse {
    "OK"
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

/// Handler для получения текста QR
pub async fn scan_qr_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(payload): Json<structs::QrRequest>,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {

    info!("POST запрос на /api/scan-qr от {}", addr);

    let raw_qr = payload.qr_content.trim();

    // 1. Вытаскиваем GTIN
    let gtin_14 = if let Some(pos) = raw_qr.find("01") {
        let start = pos + 2;

        if start + 14 <= raw_qr.len() {
            &raw_qr[start..start + 14]
        } else {
            raw_qr
        }
    } else {
        raw_qr
    };

    let search_gtin = if gtin_14.len() == 14 && gtin_14.starts_with('0') {
        &gtin_14[1..]
    } else {
        gtin_14
    };

    info!("Ищем в Open Food Facts по коду: {}", search_gtin);

    let mut recognized_text = String::new();

    let client = reqwest::Client::builder()
        .user_agent("HealthCheckerApp/1.0")
        .build()
        .unwrap();

    let url = format!(
        "https://world.openfoodfacts.org/api/v2/product/{}.json",
        search_gtin
    );

    match client.get(&url).send().await {
        Ok(resp) => {
            if let Ok(json) = resp.json::<Value>().await {
                if json["status"].as_i64() == Some(1) {

                    if let Some(additives_array) =
                        json["product"]["additives"].as_array()
                    {
                        if additives_array.is_empty() {
                            recognized_text =
                                "Товар найден, но пищевых добавок не обнаружено.".to_string();
                        } else {
                            let mut adds_list = Vec::new();

                            for add in additives_array {
                                if let Some(add_str) = add.as_str() {
                                    adds_list.push(format!("• {}", add_str));
                                }
                            }

                            recognized_text = format!(
                                "Найденные добавки:\n{}",
                                adds_list.join("\n")
                            );
                        }
                    } else {
                        recognized_text =
                            "Товар найден, но информация о добавках отсутствует.".to_string();
                    }
                } else {
                    recognized_text =
                        "Товар не найден в базе Open Food Facts.".to_string();
                }
            } else {
                recognized_text =
                    "Не удалось обработать ответ Open Food Facts.".to_string();
            }
        }
        Err(e) => {
            error!("Ошибка запроса к Open Food Facts: {}", e);

            recognized_text =
                "Ошибка при запросе к базе данных.".to_string();
        }
    }

    Ok((
        StatusCode::OK,
        Json(
            serde_json::to_value(structs::UploadResponse {
                status: "success".to_string(),
                filename: "qr_data".to_string(),
                bytes_received: raw_qr.len(),
                recognized_text,
            })
            .unwrap(),
        ),
    ))
}

/// Handler для загрузки фото
pub async fn upload_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, (StatusCode, Json<Value>)> {

    info!("POST запрос на /api/upload от {}", addr);

    while let Ok(Some(mut field)) = multipart.next_field().await {

        let name = field.name().unwrap_or("").to_string();

        if name != "file" {
            continue;
        }

        let filename = format!("{}.jpg", Uuid::new_v4());
        let filepath = Path::new("./uploads").join(&filename);

        let mut file = File::create(&filepath).await.map_err(|e| {
            error!("Ошибка создания {:?}: {}", filepath, e);

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": format!("Ошибка создания файла: {}", e)
                })),
            )
        })?;

        let mut total_bytes = 0usize;

        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    total_bytes += chunk.len();

                    if let Err(e) = file.write_all(&chunk).await {
                        error!("Ошибка записи чанка: {}", e);

                        return Err((
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(serde_json::json!({
                                "error": format!("Ошибка записи файла: {}", e)
                            })),
                        ));
                    }
                }

                Ok(None) => break,

                Err(e) => {
                    error!("Ошибка чтения тела: {}", e);

                    return Err((
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({
                            "error": format!("Обрыв соединения: {}", e)
                        })),
                    ));
                }
            }
        }

        if let Err(e) = file.flush().await {
            error!("Ошибка flush {:?}: {}", filepath, e);

            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": format!("Ошибка flush: {}", e)
                })),
            ));
        }

        drop(file);

        info!(
            "Файл сохранён: {}, {} байт — запускаю OCR",
            filename,
            total_bytes
        );

        let ocr_path = filepath.to_string_lossy().into_owned();

        let recognized_text: String =
            match tokio::task::spawn_blocking(move || {
                tesseract_ocr::recognize(&ocr_path)
                    .map_err(|e| e.to_string())
            })
            .await
        {
            Ok(Ok(text)) => text,

            Ok(Err(e)) => {
                error!("Ошибка OCR для {:?}: {}", filepath, e);
                String::new()
            }

            Err(join_err) => {
                error!("OCR-задача упала: {}", join_err);
                String::new()
            }
        };

        info!(
            "OCR завершён: {} символов для {}",
            recognized_text.chars().count(),
            filename
        );

        return Ok((
            StatusCode::OK,
            Json(
                serde_json::to_value(structs::UploadResponse {
                    status: "success".to_string(),
                    filename,
                    bytes_received: total_bytes,
                    recognized_text,
                })
                .unwrap(),
            ),
        ));
    }

    warn!("Поле 'file' не найдено");

    Err((
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({
            "error": "Поле 'file' не найдено в multipart/form-data"
        })),
    ))
}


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
