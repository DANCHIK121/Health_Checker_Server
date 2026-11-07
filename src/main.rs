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
mod health;
mod uploads;
mod product;
mod structs;
mod additives;

// mod handlers;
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
        // Проверка работоспособности сервера
        .route("/", get(|| async {Redirect::permanent("/api/health")}))
        .route("/api/health", get(health::health_handler))
        // Поиск информации о продукте
        .route("/api/product/search", post(product::search_product_handler))
        .route("/api/product/composition", post(product::receive_composition_handler))
        // Анализ добавок
        .route("/api/additives", get(additives::get_additives_handler))
        .route("/api/additives/import", post(additives::import_additives_handler))
        // Загрузка фото с телефона
        .route("/api/upload", post(uploads::upload_handler))
        
        // .route("/api/scan-qr", post(handlers::scan_qr_handler))
        // .route("/api/additives/import", post(handlers::import_additives_handler))
        // .route("/api/additives", get(handlers::get_additives_handler))
        // .route("/api/product/composition", post(handlers::receive_composition_handler))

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
