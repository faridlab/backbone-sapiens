use serde::{Deserialize, Serialize};
use std::str::FromStr;
#[cfg(feature = "openapi")]
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PasswordHistoryStatus {
    #[default]
    Active,
    Expired,
    Compromised,
    Replaced,
    Rotated,
}

impl std::fmt::Display for PasswordHistoryStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Active => write!(f, "active"),
            Self::Expired => write!(f, "expired"),
            Self::Compromised => write!(f, "compromised"),
            Self::Replaced => write!(f, "replaced"),
            Self::Rotated => write!(f, "rotated"),
        }
    }
}

impl FromStr for PasswordHistoryStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "active" => Ok(Self::Active),
            "expired" => Ok(Self::Expired),
            "compromised" => Ok(Self::Compromised),
            "replaced" => Ok(Self::Replaced),
            "rotated" => Ok(Self::Rotated),
            _ => Err(format!("Unknown PasswordHistoryStatus variant: {s}")),
        }
    }
}
