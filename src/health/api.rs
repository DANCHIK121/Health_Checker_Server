use axum::response::IntoResponse;

/// Handler для проверки работоспособности
pub async fn health_handler() -> impl IntoResponse {
    "OK"
}