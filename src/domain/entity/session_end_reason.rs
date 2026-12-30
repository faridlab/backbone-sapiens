use serde::{Deserialize, Serialize};
use std::str::FromStr;
#[cfg(feature = "openapi")]
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SessionEndReason {
    Rotated,
    Expired,
    IdleTimeout,
    SignedOut,
    SignedOutEverywhere,
    CredentialsChanged,
    AccountDisabled,
    Replayed,
    #[default]
    EndedByOperator,
}

impl std::fmt::Display for SessionEndReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rotated => write!(f, "rotated"),
            Self::Expired => write!(f, "expired"),
            Self::IdleTimeout => write!(f, "idle_timeout"),
            Self::SignedOut => write!(f, "signed_out"),
            Self::SignedOutEverywhere => write!(f, "signed_out_everywhere"),
            Self::CredentialsChanged => write!(f, "credentials_changed"),
            Self::AccountDisabled => write!(f, "account_disabled"),
            Self::Replayed => write!(f, "replayed"),
            Self::EndedByOperator => write!(f, "ended_by_operator"),
        }
    }
}

impl FromStr for SessionEndReason {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "rotated" => Ok(Self::Rotated),
            "expired" => Ok(Self::Expired),
            "idle_timeout" => Ok(Self::IdleTimeout),
            "signed_out" => Ok(Self::SignedOut),
            "signed_out_everywhere" => Ok(Self::SignedOutEverywhere),
            "credentials_changed" => Ok(Self::CredentialsChanged),
            "account_disabled" => Ok(Self::AccountDisabled),
            "replayed" => Ok(Self::Replayed),
            "ended_by_operator" => Ok(Self::EndedByOperator),
            _ => Err(format!("Unknown SessionEndReason variant: {s}")),
        }
    }
}
