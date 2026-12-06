use serde::{Deserialize, Serialize};
use sqlx::Type;
use std::str::FromStr;
#[cfg(feature = "openapi")]
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "mfa_challenge_purpose", rename_all = "snake_case")]
pub enum MFAChallengePurpose {
    SignIn,
    Enrolment,
}

impl std::fmt::Display for MFAChallengePurpose {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SignIn => write!(f, "sign_in"),
            Self::Enrolment => write!(f, "enrolment"),
        }
    }
}

impl FromStr for MFAChallengePurpose {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "sign_in" => Ok(Self::SignIn),
            "enrolment" => Ok(Self::Enrolment),
            _ => Err(format!("Unknown MFAChallengePurpose variant: {}", s)),
        }
    }
}

impl Default for MFAChallengePurpose {
    fn default() -> Self {
        Self::SignIn
    }
}
