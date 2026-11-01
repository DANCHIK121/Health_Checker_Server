use serde::Serialize;

#[derive(Serialize)]
pub struct UploadResponse {
    pub status: String,
    pub filename: String,
    pub bytes_received: usize,
    pub recognized_text: String,
}