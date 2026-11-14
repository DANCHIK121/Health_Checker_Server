use reqwest::Client;
use std::time::Duration;
use serde_json::{json, Value};

use super::{
    barcode,
    merger,
    providers::{
        open_food_facts,
        perek,
        roskachestvo,
    },
    health_score,
};

fn provider_enabled(name: &str) -> bool {
    std::env::var(name)
        .map(|value| value.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(true)
}

fn save_provider_result(
    status: &mut serde_json::Map<String, Value>,
    sources: &mut Vec<&'static str>,
    name: &'static str,
    result: Result<Value, String>,
) -> Option<Value> {
    match result {
        Ok(product) => {
            sources.push(name);

            status.insert(
                name.to_string(),
                json!({
                    "success": true,
                    "message": "Данные получены"
                }),
            );

            Some(product)
        }

        Err(error) => {
            status.insert(
                name.to_string(),
                json!({
                    "success": false,
                    "message": error
                }),
            );

            None
        }
    }
}

/// Агрегация данных из нескольких источников.
pub async fn aggregate(
    barcode_value: &str,
) -> Result<Value, String> {
    // Проверяем GTIN.
    if !barcode::is_valid_barcode(barcode_value) {
        return Err("Некорректный штрихкод".into());
    }

    // Создаём HTTP-клиент.
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(7))
        .user_agent("JarvisHealth/1.0 (food product aggregator)")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    // Настройки провайдеров.
    let off_enabled = provider_enabled("OFF_ENABLED");
    let perek_enabled = provider_enabled("PEREK_ENABLED");
    let rosk_enabled = provider_enabled("ROSKACHESTVO_ENABLED");

    // Независимые параллельные запросы.
    let off_future = async {
        if off_enabled {
            open_food_facts::fetch(&client, barcode_value).await
        } else {
            Err("Источник отключён через OFF_ENABLED".to_string())
        }
    };

    let perek_future = async {
        if perek_enabled {
            perek::fetch(&client, barcode_value).await
        } else {
            Err("Источник отключён через PEREK_ENABLED".to_string())
        }
    };

    let rosk_future = async {
        if rosk_enabled {
            roskachestvo::fetch(&client, barcode_value).await
        } else {
            Err("Источник отключён через ROSKACHESTVO_ENABLED".to_string())
        }
    };

    let (off_result, perek_result, rosk_result) = tokio::join!(
        off_future,
        perek_future,
        rosk_future
    );

    // Статусы источников.
    let mut provider_status = serde_json::Map::new();
    let mut sources: Vec<&'static str> = Vec::new();

    let off_product = save_provider_result(
        &mut provider_status,
        &mut sources,
        "open_food_facts",
        off_result,
    );

    let perek_product = save_provider_result(
        &mut provider_status,
        &mut sources,
        "perek",
        perek_result,
    );

    let rosk_product = save_provider_result(
        &mut provider_status,
        &mut sources,
        "roskachestvo",
        rosk_result,
    );

    // Проверяем, удалось ли получить хотя бы один результат.
    if off_product.is_none()
        && perek_product.is_none()
        && rosk_product.is_none()
    {
        return Err(json!({
            "success": false,
            "barcode": barcode_value,
            "message": "Не удалось получить продукт ни из одного источника",
            "provider_status": provider_status
        }).to_string());
    }

    // Объединяем данные из всех доступных источников.
    let mut product = merger::merge(
        off_product.as_ref(),
        perek_product.as_ref(),
        rosk_product.as_ref(),
    );
    
    // Рассчитываем потенциальный риск продукта.
    // Оценка выполняется после объединения данных,
    // чтобы использовать информацию всех провайдеров.
    let health_score = health_score::calculate(&product);
    
    // Преобразуем результат в JSON.
    // Вместо unwrap() возвращаем контролируемую ошибку.
    let health_score_json = serde_json::to_value(health_score)
        .map_err(|e| {
            format!("Ошибка сериализации health_score: {e}")
        })?;
    
    // Добавляем оценку в объект продукта.
    if let Some(product_object) = product.as_object_mut() {
        product_object.insert(
            "health_score".to_string(),
            health_score_json,
        );
    } else {
        return Err(
            "Ошибка: результат объединения продукта не является JSON-объектом"
                .into()
        );
    }

    // Итоговый ответ.
    Ok(json!({
        "success": true,
        "barcode": barcode_value,
        "sources": sources,
        "product": product,
        "provider_status": provider_status
    }))
}

/// Поиск кандидатов по названию во всех источниках.
pub async fn search_by_name(
    name: &str,
) -> Result<Value, String> {
    let name = name.trim();

    if name.is_empty() {
        return Err("Название продукта не указано".into());
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(7))
        .user_agent("JarvisHealth/1.0 (food product aggregator)")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let off_enabled = provider_enabled("OFF_ENABLED");
    let perek_enabled = provider_enabled("PEREK_ENABLED");
    let rosk_enabled = provider_enabled("ROSKACHESTVO_ENABLED");

    let off_future = async {
        if off_enabled {
            open_food_facts::search_by_name(&client, name, 10)
                .await
                .map(Value::Array)
        } else {
            Err("Источник отключён через OFF_ENABLED".to_string())
        }
    };

    let perek_future = async {
        if perek_enabled {
            perek::search_by_name(&client, name, 10)
                .await
                .map(Value::Array)
        } else {
            Err("Источник отключён через PEREK_ENABLED".to_string())
        }
    };

    let rosk_future = async {
        if rosk_enabled {
            roskachestvo::search_by_name(&client, name, 1)
                .await
        } else {
            Err("Источник отключён через ROSKACHESTVO_ENABLED".to_string())
        }
    };

    let (off_result, perek_result, rosk_result) = tokio::join!(
        off_future,
        perek_future,
        rosk_future
    );

    let mut provider_status = serde_json::Map::new();
    let mut candidates = serde_json::Map::new();

    let mut successful_sources = Vec::new();

    for (source, result) in [
        ("open_food_facts", off_result),
        ("perek", perek_result),
        ("roskachestvo", rosk_result),
    ] {
        match result {
            Ok(data) => {
                successful_sources.push(source);

                let count = match &data {
                    Value::Array(items) => items.len(),
                    Value::Object(_) => data
                        .get("response")
                        .and_then(Value::as_array)
                        .map(Vec::len)
                        .unwrap_or(0),
                    _ => 0,
                };

                provider_status.insert(
                    source.to_string(),
                    json!({
                        "success": true,
                        "count": count
                    }),
                );

                candidates.insert(source.to_string(), data);
            }

            Err(error) => {
                provider_status.insert(
                    source.to_string(),
                    json!({
                        "success": false,
                        "message": error
                    }),
                );
            }
        }
    }

    if successful_sources.is_empty() {
        return Err(json!({
            "success": false,
            "name": name,
            "message": "Не удалось выполнить поиск ни в одном источнике",
            "provider_status": provider_status
        }).to_string());
    }

    Ok(json!({
        "success": true,
        "query": name,
        "sources": successful_sources,
        "candidates": candidates,
        "provider_status": provider_status
    }))
}
