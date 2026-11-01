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

use crate::structs;
use crate::tesseract_ocr;

pub async fn health_handler() -> impl IntoResponse {
    "OK"
}

pub async fn upload_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    info!("POST запрос на /api/upload от {}", addr);

    while let Ok(Some(mut field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();

        if name != "file" {
            continue;
        }

        let filename = format!("{}.jpg", Uuid::new_v4());
        let filepath = Path::new("./uploads").join(&filename);

        // --- Создание файла ---
        let mut file = File::create(&filepath).await.map_err(|e| {
            error!("Ошибка создания {:?}: {}", filepath, e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Ошибка создания файла: {}", e) })),
            )
        })?;

        let mut total_bytes = 0usize;

        // --- Приём чанков с обработкой обрыва соединения ---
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

        // --- КРИТИЧНО: flush перед OCR ---
        if let Err(e) = file.flush().await {
            error!("Ошибка flush {:?}: {}", filepath, e);
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Ошибка flush: {}", e) })),
            ));
        }
        drop(file);

        info!("Файл сохранён: {}, {} байт — запускаю OCR", filename, total_bytes);

        // --- OCR вне async-контекста ---
        let ocr_path = filepath.to_string_lossy().into_owned();
        let recognized_text: String = match tokio::task::spawn_blocking(move || {
            // ← здесь конвертируем Box<dyn StdError> в String
            tesseract_ocr::recognize(&ocr_path).map_err(|e| e.to_string())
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