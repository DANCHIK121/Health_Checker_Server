use serde_json::{Map, Value};

fn get_value<'a>(value: &'a Value, paths: &[&str]) -> Option<&'a Value> {
    for path in paths {
        let mut current = Some(value);

        for part in path.split('.') {
            current = current.and_then(|v| v.get(part));
        }

        if let Some(found) = current {
            if !found.is_null() && !found.as_str().is_some_and(|s| s.trim().is_empty()) {
                return Some(found);
            }
        }
    }

    None
}

fn get_string(value: &Value, paths: &[&str]) -> Option<String> {
    let value = get_value(value, paths)?;

    if let Some(text) = value.as_str() {
        let text = text.trim();

        if !text.is_empty() {
            return Some(text.to_string());
        }
    }

    if value.is_number() {
        return Some(value.to_string());
    }

    None
}

fn get_array(value: &Value, paths: &[&str]) -> Vec<String> {
    let Some(value) = get_value(value, paths) else {
        return Vec::new();
    };

    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .collect(),

        Value::String(text) if !text.trim().is_empty() => {
            vec![text.trim().to_string()]
        }

        _ => Vec::new(),
    }
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();

    for tag in tags {
        let tag = tag.trim().to_string();

        if tag.is_empty() {
            continue;
        }

        if !result
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(&tag))
        {
            result.push(tag);
        }
    }

    result
}

fn normalize_nutrition(value: &Value) -> Value {
    let nutriments = get_value(value, &["nutriments"])
        .cloned()
        .unwrap_or(Value::Null);

    let mut nutrition = Map::new();

    for field in [
        "energy-kcal_100g",
        "proteins_100g",
        "carbohydrates_100g",
        "fat_100g",
        "saturated-fat_100g",
        "sugars_100g",
        "fiber_100g",
        "salt_100g",
        "sodium_100g",
    ] {
        if let Some(number) = nutriments.get(field) {
            if number.is_number() {
                let name = field
                    .strip_suffix("_100g")
                    .unwrap_or(field)
                    .replace('-', "_");

                nutrition.insert(name, number.clone());
            }
        }
    }

    Value::Object(nutrition)
}

/// Извлечение состава из массива product_info Роскачества.
fn extract_ingredients(product: &Value) -> Option<String> {
    let items = product.get("product_info")?.as_array()?;

    for item in items {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");

        if name.trim().eq_ignore_ascii_case("состав") {
            return item
                .get("info")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
    }

    None
}

/// Структуризация данных одного провайдера.
pub fn normalize(source: &str, raw: &Value) -> Value {
    // Учитываем различные оболочки API.
    let product = get_product_root(raw);

    let name = get_string(
        product,
        &["product_name_ru", "product_name", "name", "title"],
    );

    let ingredients = get_string(
        product,
        &[
            "ingredients_text_ru",
            "ingredients_text",
            "ingredients",
            "composition",
        ],
    )
    .or_else(|| {
        if source == "roskachestvo" {
            extract_ingredients(product)
        } else {
            None
        }
    });

    let brand = get_string(product, &["brands", "brand", "manufacturer"]);

    let image = get_string(
        product,
        &["image_url", "image", "photo", "thumbnail", "research.image"],
    );

    let additives = normalize_tags(get_array(
        product,
        &["additives_tags", "additives", "e_additives"],
    ));

    let allergens = normalize_tags(get_array(product, &["allergens_tags", "allergens"]));

    let categories = normalize_tags(get_array(
        product,
        &["categories_tags", "categories", "category_name"],
    ));

    let nutrition = normalize_nutrition(product);

    let rating = get_value(product, &["total_rating", "rating"])
        .cloned()
        .unwrap_or(Value::Null);

    let criteria_ratings = get_value(product, &["criteria_ratings"])
        .cloned()
        .unwrap_or(Value::Null);

    let quality_info = serde_json::json!({
        "rating": rating,
        "criteria_ratings": criteria_ratings,
        "worth": get_value(product, &["worth"])
            .cloned()
            .unwrap_or(Value::Null),
        "research": get_value(product, &["research"])
            .cloned()
            .unwrap_or(Value::Null),
        "product_link": get_value(product, &["product_link"])
            .cloned()
            .unwrap_or(Value::Null),
        "price": get_value(product, &["price"])
            .cloned()
            .unwrap_or(Value::Null),
    });

    serde_json::json!({
        "source": source,
        "name": name,
        "brand": brand,
        "image": image,
        "ingredients": ingredients,
        "additives": additives,
        "allergens": allergens,
        "categories": categories,
        "nutrition": nutrition,
        "quality": quality_info
    })
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Object(v) => v.is_empty(),
        Value::Array(v) => v.is_empty(),
        Value::String(v) => v.trim().is_empty(),
        _ => false,
    }
}

/// Выбирает непустой объект продукта из возможных оболочек API.
fn get_product_root(raw: &Value) -> &Value {
    let paths = [
        "response.product",
        "response",
        "product",
        "data",
    ];

    for path in paths {
        if let Some(value) = get_value(raw, &[path]) {
            if !is_empty(value) {
                return value;
            }
        }
    }

    raw
}
