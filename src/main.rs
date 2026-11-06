use std::path::Path;
use std::net::SocketAddr;
use tracing::{error, info};

use axum::{
    Router,
    response::Redirect,
    routing::{get, post},
    extract::{DefaultBodyLimit},
};

// Модули проекта
mod structs;
mod handlers;
mod tesseract_ocr;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    // Директория для хранения полученных фото
    let upload_dir = "./uploads";
    if !Path::new(upload_dir).exists() {
        info!("Директория {} не найдена, создаем...", upload_dir);
        tokio::fs::create_dir_all(upload_dir)
            .await
            .expect("Не удалось создать директорию uploads");
    }

    // Настройка хендлеров
    let app = Router::new()
        .route("/", get(|| async {Redirect::permanent("/api/health")}))
        .route("/api/health", get(handlers::health_handler))
        .route("/api/upload", post(handlers::upload_handler))
        .route("/api/scan-qr", post(handlers::scan_qr_handler))
        //.route("/api/additives/import", post(handlers::import_additives_handler))
        .route("/api/additives", get(handlers::get_additives_handler))
        .route("/api/product/composition", post(handlers::receive_composition_handler))

        // Ограничение по размеру приходящего пакета
        .layer(DefaultBodyLimit::max(20 * 1024 * 1024));

    let bind_addr = "0.0.0.0:4000";
    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .unwrap_or_else(|e| {error!("Не удалось привязать {}: {}", bind_addr, e); 
                             panic!("Не удалось привязать {}: {}", bind_addr, e)});

    info!("Сервер запущен на http://{}", bind_addr);
    info!("Внешний адрес: https://health-checker-analyse-server.cloudpub.ru");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
