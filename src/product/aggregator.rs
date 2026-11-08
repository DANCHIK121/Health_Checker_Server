use reqwest::Client;
use std::time::Duration;
use serde_json::{json, Value};

// Файлы проекта
use super::providers::{open_food_facts, perek};

/// Собирает все данные о продукте из разных источников
pub async fn aggregate(barcode: &str) -> Result<Value, String> {
    if !super::barcode::is_valid_barcode(barcode) {
        return Err("Некорректный штрихкод".into());
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("JarvisHealth/1.0 (food product aggregator)")
        .build()
        .map_err(|e| format!("Ошибка создания HTTP-клиента: {e}"))?;

    let off_enabled = std::env::var("OFF_ENABLED")
        .map(|v| v != "false")
        .unwrap_or(true);

    let perek_enabled = std::env::var("PEREK_ENABLED")
        .map(|v| v != "false")
        .unwrap_or(true);

    let off_future = async {
        if off_enabled {
            open_food_facts::fetch(&client, barcode).await
        } else {
            Err("Источник отключён".to_string())
        }
    };

    let perek_future = async {
        if perek_enabled {
            perek::fetch(&client, barcode).await
        } else {
            Err("Источник отключён".to_string())
        }
    };

    let (off_result, perek_result) =
        tokio::join!(off_future, perek_future);

    let mut sources = Vec::new();
    let mut provider_status = serde_json::Map::new();

    let mut products = serde_json::Map::new();

    match off_result {
        Ok(product) => {
            sources.push("open_food_facts");
            products.insert("open_food_facts".into(), product);

            provider_status.insert(
                "open_food_facts".into(),
                json!({
                    "success": true,
                    "message": "Данные получены"
                }),
            );
        }
        Err(error) => {
            provider_status.insert(
                "open_food_facts".into(),
                json!({
                    "success": false,
                    "message": error
                }),
            );
        }
    }

    match perek_result {
        Ok(product) => {
            sources.push("perek");
            products.insert("perek".into(), product);

            provider_status.insert(
                "perek".into(),
                json!({
                    "success": true,
                    "message": "Данные получены"
                }),
            );
        }
        Err(error) => {
            provider_status.insert(
                "perek".into(),
                json!({
                    "success": false,
                    "message": error
                }),
            );
        }
    }

    if products.is_empty() {
        return Err(json!({
            "message": "Продукт не найден ни в одном источнике",
            "provider_status": provider_status
        }).to_string());
    }

    Ok(json!({
        "barcode": barcode,
        "sources": sources,
        "products": products,
        "provider_status": provider_status
    }))
}