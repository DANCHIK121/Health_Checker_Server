use serde_json::Value;

/// Извлекает числовое значение из JSON.
/// Поддерживает как числа, так и строки с числами.
fn number(value: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|key| {
        let value = value.get(*key)?;

        let number = value
            .as_f64()
            .or_else(|| value.as_str()?.parse().ok())?;

        (number.is_finite() && number >= 0.0)
            .then_some(number)
    })
}

/// Преобразует значение в балл от 0 до max.
/// Чем выше значение показателя, тем выше потенциальный риск.
fn band(value: f64, low: f64, high: f64, max: u8) -> u8 {
    if value <= low {
        0
    } else if value >= high {
        max
    } else {
        (((value - low) / (high - low)) * max as f64)
            .round() as u8
    }
}

/// Рассчитывает оценку пищевой ценности.
///
/// Возвращает:
/// - балл риска 0..100;
/// - вес фактора;
/// - пояснение.
pub fn calculate(nutrition: &Value) -> Option<(u8, u8, String)> {
    if !nutrition.is_object() {
        return None;
    }

    let mut weighted = 0.0;
    let mut total_weight = 0.0;
    let mut notes = Vec::new();

    // Сахар: 5–22.5 г на 100 г.
    if let Some(v) = number(
        nutrition,
        &["sugars", "sugars_100g", "sugar_100g"],
    ) {
        let score = band(v, 5.0, 22.5, 100);

        weighted += score as f64 * 15.0;
        total_weight += 15.0;

        notes.push(format!("сахара: {v:.1} г/100 г"));
    }

    // Соль.
    // Если соли нет, пробуем рассчитать её из натрия.
    let salt = number(nutrition, &["salt", "salt_100g"])
        .or_else(|| {
            number(nutrition, &["sodium", "sodium_100g"])
                .map(|v| v * 2.5)
        });

    if let Some(v) = salt {
        let score = band(v, 0.3, 1.5, 100);

        weighted += score as f64 * 15.0;
        total_weight += 15.0;

        notes.push(format!("соль (расчётная): {v:.2} г/100 г"));
    }

    // Насыщенные жиры.
    if let Some(v) = number(
        nutrition,
        &["saturated_fat", "saturated-fat_100g"],
    ) {
        let score = band(v, 1.5, 5.0, 100);

        weighted += score as f64 * 10.0;
        total_weight += 10.0;

        notes.push(format!("насыщенные жиры: {v:.1} г/100 г"));
    }

    // Энергетическая ценность.
    if let Some(v) = number(
        nutrition,
        &["energy_kcal", "energy-kcal_100g", "energy-kcal"],
    ) {
        let score = band(v, 200.0, 500.0, 100);

        weighted += score as f64 * 5.0;
        total_weight += 5.0;

        notes.push(format!(
            "энергетическая ценность: {v:.0} ккал/100 г"
        ));
    }

    // Клетчатка немного снижает итоговый риск.
    if let Some(fiber) = number(
        nutrition,
        &["fiber", "fiber_100g"],
    ) {
        let score = 100_u8.saturating_sub(
            band(fiber, 0.0, 6.0, 30),
        );

        weighted += score as f64 * 2.5;
        total_weight += 2.5;

        notes.push(format!("клетчатка: {fiber:.1} г/100 г"));
    }

    // Белок также учитывается как небольшой благоприятный фактор.
    if let Some(protein) = number(
        nutrition,
        &["proteins", "proteins_100g", "protein_100g"],
    ) {
        let score = 100_u8.saturating_sub(
            band(protein, 0.0, 15.0, 20),
        );

        weighted += score as f64 * 2.5;
        total_weight += 2.5;

        notes.push(format!("белок: {protein:.1} г/100 г"));
    }

    if total_weight == 0.0 {
        return None;
    }

    let score = (weighted / total_weight)
        .round()
        .clamp(0.0, 100.0) as u8;

    Some((
        score,
        total_weight.round() as u8,
        notes.join("; "),
    ))
}
