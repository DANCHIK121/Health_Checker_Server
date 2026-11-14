use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    ModerateLow,
    Moderate,
    Elevated,
    High,
    InsufficientData,
}

impl RiskLevel {
    pub fn from_score(score: u8) -> Self {
        match score {
            1..=20 => Self::Low,
            21..=40 => Self::ModerateLow,
            41..=60 => Self::Moderate,
            61..=80 => Self::Elevated,
            81..=100 => Self::High,
            _ => Self::InsufficientData,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Низкий потенциальный риск",
            Self::ModerateLow => "Умеренно низкий потенциальный риск",
            Self::Moderate => "Умеренный потенциальный риск",
            Self::Elevated => "Повышенный потенциальный риск",
            Self::High => "Высокий потенциальный риск",
            Self::InsufficientData => "Недостаточно данных",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct FactorScore {
    pub score: Option<u8>,
    pub weight: u8,
    pub included: bool,
    pub note: String,
}
