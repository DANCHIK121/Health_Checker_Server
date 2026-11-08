use serde::Deserialize;

/// Запрос на поиск продукта по штрихкоду
#[derive(Debug, Deserialize)]
pub struct ProductSearchRequest {
    pub barcode: String,
}
