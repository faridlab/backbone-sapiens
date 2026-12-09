use super::AuditMetadata;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::state_machine::{
    PasswordResetTokenState, PasswordResetTokenStateMachine, StateMachineError,
};

/// Strongly-typed ID for `PasswordResetToken`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PasswordResetTokenId(pub Uuid);

impl PasswordResetTokenId {
    #[must_use]
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }
    #[must_use]
    pub fn generate() -> Self {
        Self(Uuid::new_v4())
    }
    #[must_use]
    pub fn into_inner(self) -> Uuid {
        self.0
    }
}

impl std::fmt::Display for PasswordResetTokenId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for PasswordResetTokenId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for PasswordResetTokenId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<PasswordResetTokenId> for Uuid {
    fn from(id: PasswordResetTokenId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for PasswordResetTokenId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for PasswordResetTokenId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub(crate) is_used: bool,
    pub used_at: Option<DateTime<Utc>>,
    pub ip_address: Option<String>,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl PasswordResetToken {
    /// Create a builder for `PasswordResetToken`
    #[must_use]
    pub fn builder() -> PasswordResetTokenBuilder {
        <PasswordResetTokenBuilder as Default>::default()
    }

    /// Create a new `PasswordResetToken` with required fields
    #[must_use]
    pub fn new(
        user_id: Uuid,
        token_hash: String,
        expires_at: DateTime<Utc>,
        is_used: bool,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            token_hash,
            expires_at,
            is_used,
            used_at: None,
            ip_address: None,
            metadata: AuditMetadata::default(),
        }
    }

    /// Get the entity's unique identifier
    #[must_use]
    pub fn id(&self) -> &Uuid {
        &self.id
    }

    /// Get a strongly-typed ID for this entity
    #[must_use]
    pub fn typed_id(&self) -> PasswordResetTokenId {
        PasswordResetTokenId(self.id)
    }

    /// Get when this entity was created
    #[must_use]
    pub fn created_at(&self) -> Option<&DateTime<Utc>> {
        self.metadata.created_at.as_ref()
    }

    /// Get when this entity was last updated
    #[must_use]
    pub fn updated_at(&self) -> Option<&DateTime<Utc>> {
        self.metadata.updated_at.as_ref()
    }

    /// Check if this entity is soft deleted
    #[must_use]
    pub fn is_deleted(&self) -> bool {
        self.metadata.deleted_at.is_some()
    }

    /// Check if this entity is active (not deleted)
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.metadata.deleted_at.is_none()
    }

    /// Get when this entity was deleted
    #[must_use]
    pub fn deleted_at(&self) -> Option<&DateTime<Utc>> {
        self.metadata.deleted_at.as_ref()
    }

    /// Get who created this entity
    #[must_use]
    pub fn created_by(&self) -> Option<&Uuid> {
        self.metadata.created_by.as_ref()
    }

    /// Get who last updated this entity
    #[must_use]
    pub fn updated_by(&self) -> Option<&Uuid> {
        self.metadata.updated_by.as_ref()
    }

    /// Get who deleted this entity
    #[must_use]
    pub fn deleted_by(&self) -> Option<&Uuid> {
        self.metadata.deleted_by.as_ref()
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `used_at` field (chainable)
    #[must_use]
    pub fn with_used_at(mut self, value: DateTime<Utc>) -> Self {
        self.used_at = Some(value);
        self
    }

    /// Set the `ip_address` field (chainable)
    #[must_use]
    pub fn with_ip_address(mut self, value: String) -> Self {
        self.ip_address = Some(value);
        self
    }

    // ==========================================================
    // State Machine
    // ==========================================================

    /// Transition to a new state via the `is_used` state machine.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the transition is not permitted from the current state.
    /// Use this method instead of assigning `self.is_used` directly.
    pub fn transition_to(
        &mut self,
        new_state: PasswordResetTokenState,
    ) -> Result<(), StateMachineError> {
        let current = self
            .is_used
            .to_string()
            .parse::<PasswordResetTokenState>()?;
        let mut sm = PasswordResetTokenStateMachine::from_state(current);
        sm.transition_to_state(new_state)?;
        self.is_used = new_state
            .to_string()
            .parse::<bool>()
            .map_err(|e| StateMachineError::InvalidState(e.to_string()))?;
        Ok(())
    }

    // ==========================================================
    // Partial Update
    // ==========================================================

    /// Apply partial updates from a map of field name to JSON value
    pub fn apply_patch(&mut self, fields: std::collections::HashMap<String, serde_json::Value>) {
        for (key, value) in fields {
            match key.as_str() {
                "user_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.user_id = v;
                    }
                }
                "token_hash" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.token_hash = v;
                    }
                }
                "expires_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.expires_at = v;
                    }
                }
                "used_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.used_at = v;
                    }
                }
                "ip_address" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.ip_address = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for PasswordResetToken {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "PasswordResetToken"
    }
}

impl backbone_core::PersistentEntity for PasswordResetToken {
    fn write_protected_fields() -> &'static [&'static str] {
        &["token_hash"]
    }
    fn state_fields() -> &'static [&'static str] {
        &["is_used"]
    }
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] =
            &[backbone_core::Reference::new("user_id", "users", "id")];
        REFERENCES
    }
    fn entity_id(&self) -> String {
        self.id.to_string()
    }
    fn set_entity_id(&mut self, id: String) {
        if let Ok(key) = uuid::Uuid::parse_str(&id) {
            self.id = key;
        }
    }
    fn created_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.metadata.created_at
    }
    fn set_created_at(&mut self, ts: chrono::DateTime<chrono::Utc>) {
        self.metadata.created_at = Some(ts);
    }
    fn updated_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.metadata.updated_at
    }
    fn set_updated_at(&mut self, ts: chrono::DateTime<chrono::Utc>) {
        self.metadata.updated_at = Some(ts);
    }
    fn deleted_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.metadata.deleted_at
    }
    fn set_deleted_at(&mut self, ts: Option<chrono::DateTime<chrono::Utc>>) {
        self.metadata.deleted_at = ts;
    }
}

impl backbone_orm::EntityRepoMeta for PasswordResetToken {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("user_id".to_string(), "uuid".to_string());
        m.insert("expires_at".to_string(), "timestamptz".to_string());
        m.insert("used_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &[]
    }
    fn secret_fields() -> &'static [&'static str] {
        &["tokenHash"]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "user" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[("user", "users", "userId")]
    }
}

/// Builder for the `PasswordResetToken` entity
///
/// Provides a fluent API for constructing `PasswordResetToken` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct PasswordResetTokenBuilder {
    user_id: Option<Uuid>,
    token_hash: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    is_used: Option<bool>,
    used_at: Option<DateTime<Utc>>,
    ip_address: Option<String>,
}

impl PasswordResetTokenBuilder {
    /// Set the `user_id` field (required)
    #[must_use]
    pub fn user_id(mut self, value: Uuid) -> Self {
        self.user_id = Some(value);
        self
    }

    /// Set the `token_hash` field (required)
    #[must_use]
    pub fn token_hash(mut self, value: String) -> Self {
        self.token_hash = Some(value);
        self
    }

    /// Set the `expires_at` field (required)
    #[must_use]
    pub fn expires_at(mut self, value: DateTime<Utc>) -> Self {
        self.expires_at = Some(value);
        self
    }

    /// Set the `is_used` field (default: `false`)
    #[must_use]
    pub fn is_used(mut self, value: bool) -> Self {
        self.is_used = Some(value);
        self
    }

    /// Set the `used_at` field (optional)
    #[must_use]
    pub fn used_at(mut self, value: DateTime<Utc>) -> Self {
        self.used_at = Some(value);
        self
    }

    /// Set the `ip_address` field (optional)
    #[must_use]
    pub fn ip_address(mut self, value: String) -> Self {
        self.ip_address = Some(value);
        self
    }

    /// Build the `PasswordResetToken` entity
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build(self) -> Result<PasswordResetToken, String> {
        let user_id = self
            .user_id
            .ok_or_else(|| "user_id is required".to_string())?;
        let token_hash = self
            .token_hash
            .ok_or_else(|| "token_hash is required".to_string())?;
        let expires_at = self
            .expires_at
            .ok_or_else(|| "expires_at is required".to_string())?;

        Ok(PasswordResetToken {
            id: Uuid::new_v4(),
            user_id,
            token_hash,
            expires_at,
            is_used: self.is_used.unwrap_or(false),
            used_at: self.used_at,
            ip_address: self.ip_address,
            metadata: AuditMetadata::default(),
        })
    }
}
