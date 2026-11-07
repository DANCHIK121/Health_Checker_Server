use axum::{
    extract::ConnectInfo,
    response::IntoResponse,
};
use std::{
    time::Instant,
    net::SocketAddr,
};
use uuid::Uuid;
use tracing::info;

/// Handler для проверки работоспособности.
pub async fn health_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> impl IntoResponse {
    let request_id = Uuid::new_v4();
    let started = Instant::now();

    info!(
        request_id = %request_id,
        client = %addr,
        method = "GET",
        endpoint = "/api/health",
        "Получен health-check запрос"
    );

    let elapsed = started.elapsed().as_millis();

    info!(
        request_id = %request_id,
        client = %addr,
        elapsed_ms = elapsed,
        status = 200,
        "Health-check успешно выполнен"
    );

    "OK"
}
