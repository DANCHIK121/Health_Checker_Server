// Файлы проекта
mod api;
mod models;
mod merger;
mod barcode;
mod services;
mod normalizer;
mod aggregator;

mod providers;
mod health_score;

pub use api::{
    search_product_handler,
    receive_composition_handler,
};
