use serde_json::Value;

use super::additives;
use super::ingredients;
use super::models::{FactorScore, RiskLevel};
use super::nutrition;
use super::processing;

/// Максимальный вес всех учитываемых факторов:
/// питание — 50, NOVA — 20, состав — 15.
const MAX_WEIGHT: u8 = 85;

/// Минимальный вес данных для публикации итоговой оценки.
const MIN_WEIGHT: u8 = 25;

/// Итоговая оценка потенциального риска.
#[derive(Debug, serde::Serialize)]
pub struct HealthScore {
    /// Итоговый балл от 1 до 100.
    /// None означает, что данных недостаточно.
    pub score: Option<u8>,

    /// Категория риска.
    pub level: RiskLevel,

    /// Текстовое описание категории.
    pub label: String,

    /// Покрытие доступными данными в процентах.
    pub coverage_percent: u8,

    /// Подробности по каждому фактору.
    pub factors: Vec<FactorScore>,

    /// Дополнительные предупреждения.
    pub warnings: Vec<String>,
}

/// Рассчитывает итоговую оценку продукта.
pub fn calculate(product: &Value) -> HealthScore {
    let mut factors = Vec::new();
    let mut warnings = Vec::new();

    let mut weighted_sum = 0.0;
    let mut total_weight = 0_u8;

    // 1. Пищевая ценность.
    if let Some(nutrition_data) = product.get("nutrition") {
        if let Some((score, weight, note)) =
            nutrition::calculate(nutrition_data)
        {
            weighted_sum += score as f64 * weight as f64;
            total_weight += weight;

            factors.push(FactorScore {
                score: Some(score),
                weight,
                included: true,
                note,
            });
        } else {
            factors.push(FactorScore {
                score: None,
                weight: 50,
                included: false,
                note: "Недостаточно данных о пищевой ценности".into(),
            });
        }
    } else {
        factors.push(FactorScore {
            score: None,
            weight: 50,
            included: false,
            note: "Пищевая ценность не указана".into(),
        });
    }

    // 2. Степень промышленной обработки NOVA.
    if let Some((score, weight, note)) =
        processing::calculate(product)
    {
        weighted_sum += score as f64 * weight as f64;
        total_weight += weight;

        factors.push(FactorScore {
            score: Some(score),
            weight,
            included: true,
            note,
        });
    } else {
        factors.push(FactorScore {
            score: None,
            weight: 20,
            included: false,
            note: "Группа NOVA не определена".into(),
        });
    }

    // 3. Маркеры в составе.
    if let Some((score, weight, note)) =
        ingredients::calculate(product)
    {
        weighted_sum += score as f64 * weight as f64;
        total_weight += weight;

        factors.push(FactorScore {
            score: Some(score),
            weight,
            included: true,
            note,
        });

        if score >= 100 {
            warnings.push(
                "Обнаружен маркер частично гидрогенизированных жиров. Проверьте состав и маркировку.".into()
            );
        }
    } else {
        factors.push(FactorScore {
            score: None,
            weight: 15,
            included: false,
            note: "Состав продукта отсутствует".into(),
        });
    }

    // 4. Пищевые добавки.
    // Пока не влияют на итоговый балл без проверенного реестра.
    let (_, has_additives, additive_note) =
        additives::assess(product);

    factors.push(FactorScore {
        score: None,
        weight: 0,
        included: false,
        note: additive_note,
    });

    if has_additives {
        warnings.push(
            "В составе указаны пищевые добавки. Их наличие само по себе не означает опасность.".into()
        );
    }

    // 5. Проверка аллергенов.
    if let Some(allergens) = product
        .get("allergens")
        .and_then(Value::as_array)
    {
        if !allergens.is_empty() {
            warnings.push(format!(
                "В продукте указаны аллергены: {}. Учитывайте индивидуальную переносимость.",
                allergens
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }

    // 6. Рассчитываем покрытие данными.
    let coverage_percent = (
        total_weight as f64 / MAX_WEIGHT as f64 * 100.0
    )
        .round()
        .clamp(0.0, 100.0) as u8;

    // 7. Не публикуем итог при недостаточном количестве данных.
    let score = if total_weight >= MIN_WEIGHT {
        Some(
            (weighted_sum / total_weight as f64)
                .round()
                .clamp(1.0, 100.0) as u8
        )
    } else {
        warnings.push(
            "Недостаточно данных для надёжной ориентировочной оценки.".into()
        );

        None
    };

    let level = score
        .map(RiskLevel::from_score)
        .unwrap_or(RiskLevel::InsufficientData);

    let label = level.label().to_string();

    warnings.push(
        "Оценка является ориентировочной и не заменяет медицинскую консультацию.".into()
    );

    HealthScore {
        score,
        level,
        label,
        coverage_percent,
        factors,
        warnings,
    }
}
