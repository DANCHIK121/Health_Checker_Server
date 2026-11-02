use serde::{Serialize, Deserialize};

#[derive(Serialize)]
pub struct UploadResponse {
    pub status: String,
    pub filename: String,
    pub bytes_received: usize,
    pub recognized_text: String,
}

#[derive(Deserialize)]
pub struct QrRequest {
    pub qr_content: String,
}
