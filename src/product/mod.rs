// Файлы проекта
mod api;
mod models;
mod merger;
mod barcode;
mod services;
mod providers;
mod normalizer;
mod aggregator;

pub use api::{
    search_product_handler,
    receive_composition_handler,
};
