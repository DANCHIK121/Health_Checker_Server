use serde_json::{Map, Number, Value};

fn get_value<'a>(value: &'a Value, paths: &[&str]) -> Option<&'a Value> {
    for path in paths {
        let mut current = Some(value);

        for part in path.split('.') {
            current = current.and_then(|v| v.get(part));
        }

        if let Some(found) = current {
            if !found.is_null()
                && !found.as_str().is_some_and(|s| s.trim().is_empty())
            {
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

/// Извлекает числовое значение, включая числа в виде строк.
fn get_number(value: &Value, paths: &[&str]) -> Option<f64> {
    let value = get_value(value, paths)?;

    let number = value
        .as_f64()
        .or_else(|| value.as_str()?.trim().replace(',', ".").parse().ok())?;

    if number.is_finite() && number >= 0.0 {
        Some(number)
    } else {
        None
    }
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

/// Нормализует пищевую ценность.
fn normalize_nutrition(value: &Value) -> Value {
    // Возможные места хранения пищевой ценности.
    let sources = [
        get_value(value, &["nutriments"]),
        get_value(value, &["nutrition"]),
        Some(value),
    ];

    let mut nutrition = Map::new();

    // Исходное поле -> единое имя в нашем агрегаторе.
    let fields = [
        (&["energy-kcal_100g", "energy_kcal_100g", "energy_kcal", "calories_100g", "calories"][..], "energy_kcal"),
        (&["proteins_100g", "protein_100g", "proteins", "protein"][..], "proteins"),
        (&["carbohydrates_100g", "carbohydrates"][..], "carbohydrates"),
        (&["fat_100g", "fat"][..], "fat"),
        (&["saturated-fat_100g", "saturated_fat_100g", "saturated_fat"][..], "saturated_fat"),
        (&["sugars_100g", "sugar_100g", "sugars", "sugar"][..], "sugars"),
        (&["fiber_100g", "dietary_fiber_100g", "fiber"][..], "fiber"),
        (&["salt_100g", "salt"][..], "salt"),
        (&["sodium_100g", "sodium"][..], "sodium"),
    ];

    for (source_fields, normalized_field) in fields {
        // Не перезаписываем уже найденное значение.
        if nutrition.contains_key(normalized_field) {
            continue;
        }

        let mut found = None;

        for source in sources.iter().flatten() {
            found = get_number(source, source_fields);

            if found.is_some() {
                break;
            }
        }

        if let Some(number) = found {
            if let Some(number) = Number::from_f64(number) {
                nutrition.insert(
                    normalized_field.to_string(),
                    Value::Number(number),
                );
            }
        }
    }

    Value::Object(nutrition)
}

/// Извлечение состава из массива product_info Роскачества.
fn extract_ingredients(product: &Value) -> Option<String> {
    let items = product.get("product_info")?.as_array()?;

    for item in items {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("");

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

    let brand = get_string(
        product,
        &["brands", "brand", "manufacturer"],
    );

    let image = get_string(
        product,
        &[
            "image_url",
            "image",
            "photo",
            "thumbnail",
            "research.image",
        ],
    );

    // Пищевые добавки.
    let additives = normalize_tags(get_array(
        product,
        &["additives_tags", "additives", "e_additives"],
    ));

    // Аллергены.
    let allergens = normalize_tags(get_array(
        product,
        &["allergens_tags", "allergens"],
    ));

    // Категории.
    let categories = normalize_tags(get_array(
        product,
        &["categories_tags", "categories", "category_name"],
    ));

    // Пищевая ценность.
    let nutrition = normalize_nutrition(product);

    // NOVA.
    let nova_group = get_value(
        product,
        &[
            "nova_group",
            "nova_groups",
            "nova_group_100g",
        ],
    )
    .cloned()
    .unwrap_or(Value::Null);

    // Nutri-Score.
    let nutriscore_grade = get_value(
        product,
        &[
            "nutriscore_grade",
            "nutrition_grades",
            "nutri_score",
        ],
    )
    .cloned()
    .unwrap_or(Value::Null);

    // Данные Роскачества.
    let rating = get_value(
        product,
        &["total_rating", "rating"],
    )
    .cloned()
    .unwrap_or(Value::Null);

    let criteria_ratings = get_value(
        product,
        &["criteria_ratings"],
    )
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

        // Поля для системы оценки.
        "nova_group": nova_group,
        "nutriscore_grade": nutriscore_grade,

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
