use serde::Deserialize;

/// Запрос на поиск продукта по штрихкоду или названию.
#[derive(Debug, Deserialize)]
pub struct ProductSearchRequest {
    #[serde(default)]
    pub barcode: Option<String>,

    #[serde(default)]
    pub name: Option<String>,
}