mod calculator;
mod models;
mod nutrition;
mod processing;
mod additives;
mod ingredients;

// Основная функция расчёта
pub use calculator::{calculate, HealthScore};

// Типы, используемые в оценке
pub use models::{FactorScore, RiskLevel};
