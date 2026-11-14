use serde_json::{json, Value};

use super::normalizer;

fn non_empty(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}

fn choose_field(
    sources: &[(&str, &Value)],
    field: &str,
) -> (Value, Option<String>) {
    for (source_name, source) in sources {
        let value = source
            .get(field)
            .cloned()
            .unwrap_or(Value::Null);

        if non_empty(&value) {
            return (
                value,
                Some((*source_name).to_string()),
            );
        }
    }

    (Value::Null, None)
}

fn merge_arrays(
    sources: &[(&str, &Value)],
    field: &str,
) -> Value {
    let mut result: Vec<String> = Vec::new();

    for (_, source) in sources {
        if let Some(items) = source.get(field).and_then(Value::as_array) {
            for item in items {
                let Some(text) = item.as_str() else {
                    continue;
                };

                let text = text.trim();

                if text.is_empty() {
                    continue;
                }

                if !result.iter().any(|existing| {
                    existing.eq_ignore_ascii_case(text)
                }) {
                    result.push(text.to_string());
                }
            }
        }
    }

    json!(result)
}

fn merge_nutrition(
    sources: &[(&str, &Value)],
) -> (Value, Value) {
    let mut result = serde_json::Map::new();
    let mut field_sources = serde_json::Map::new();

    for (source_name, source) in sources {
        let Some(nutrition) = source
            .get("nutrition")
            .and_then(Value::as_object)
        else {
            continue;
        };

        for (field, value) in nutrition {
            if !non_empty(value) || result.contains_key(field) {
                continue;
            }

            result.insert(field.clone(), value.clone());

            field_sources.insert(
                field.clone(),
                json!(source_name),
            );
        }
    }

    (
        Value::Object(result),
        Value::Object(field_sources),
    )
}

fn collect_conflicts(
    sources: &[(&str, &Value)],
    field: &str,
) -> Vec<Value> {
    let values: Vec<Value> = sources
        .iter()
        .filter_map(|(name, source)| {
            let value = source.get(field)?;

            if non_empty(value) {
                Some(json!({
                    "source": name,
                    "value": value
                }))
            } else {
                None
            }
        })
        .collect();

    let mut conflicts = Vec::new();

    if values.len() > 1 {
        let first = &values[0]["value"];

        if values.iter().skip(1).any(|item| {
            &item["value"] != first
        }) {
            conflicts.push(json!({
                "field": field,
                "values": values
            }));
        }
    }

    conflicts
}

/// Объединяет данные трёх провайдеров.
pub fn merge(
    off_raw: Option<&Value>,
    perek_raw: Option<&Value>,
    roskachestvo_raw: Option<&Value>,
) -> Value {
    let off = off_raw
        .map(|v| normalizer::normalize("open_food_facts", v))
        .unwrap_or(Value::Null);

    let perek = perek_raw
        .map(|v| normalizer::normalize("perek", v))
        .unwrap_or(Value::Null);

    let roskachestvo = roskachestvo_raw
        .map(|v| normalizer::normalize("roskachestvo", v))
        .unwrap_or(Value::Null);

    let sources = [
        ("open_food_facts", &off),
        ("perek", &perek),
        ("roskachestvo", &roskachestvo),
    ];

    let mut field_sources = serde_json::Map::new();

    let (name, name_source) = choose_field(&sources, "name");
    let (brand, brand_source) = choose_field(&sources, "brand");
    let (image, image_source) = choose_field(&sources, "image");
    let (ingredients, ingredients_source) = choose_field(&sources, "ingredients");

    // Группа промышленной обработки NOVA.
    let (nova_group, nova_source) = choose_field(&sources, "nova_group");
    
    // Оценка Nutri-Score, если доступна.
    let (nutriscore_grade, nutriscore_source) = choose_field(&sources, "nutriscore_grade");

    for (field, source) in [
        ("name", name_source),
        ("brand", brand_source),
        ("image", image_source),
        ("ingredients", ingredients_source),
        ("nova_group", nova_source),
        ("nutriscore_grade", nutriscore_source),
    ] {
        if let Some(source) = source {
            field_sources.insert(field.to_string(), json!(source));
        }
    }

    let additives = merge_arrays(&sources, "additives");
    let allergens = merge_arrays(&sources, "allergens");
    let categories = merge_arrays(&sources, "categories");

    let (nutrition, nutrition_sources) =
        merge_nutrition(&sources);

    let mut conflicts = collect_conflicts(
        &sources,
        "ingredients",
    );

    conflicts.extend(collect_conflicts(
        &sources,
        "brand",
    ));

    let quality = roskachestvo
        .get("quality")
        .cloned()
        .unwrap_or(Value::Null);

    json!({
        "name": name,

        // Совместимость с мобильным приложением
        "product_name": name,
        "product_name_ru": name,

        "brand": brand,
        "brands": brand,

        "image": image,
        "image_url": image,

        "ingredients": ingredients,
        "ingredients_text": ingredients,
        "ingredients_text_ru": ingredients,

        "additives": additives,
        "additives_tags": additives,

        "allergens": allergens,
        "allergens_tags": allergens,

        "categories": categories,
        "categories_tags": categories,

        "nutrition": nutrition,

        "nova_group": nova_group,
        "nutriscore_grade": nutriscore_grade,

        "quality": quality,

        "field_sources": field_sources,
        "nutrition_sources": nutrition_sources,
        "conflicts": conflicts,

        "provider_data": {
            "open_food_facts": off,
            "perek": perek,
            "roskachestvo": roskachestvo
        }
    })
}
