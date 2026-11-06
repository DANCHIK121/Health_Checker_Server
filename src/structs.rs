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

#[derive(Debug, Deserialize, Serialize)]
pub struct ProductCompositionRequest {
    pub barcode: String,
    pub product_name: Option<String>,
    pub ingredients_text: Option<String>,
    pub additives_tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProductCompositionResponse {
    pub status: String,
    pub barcode: String,
    pub message: String,
    pub additives_count: usize,
}

