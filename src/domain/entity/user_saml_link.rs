use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::UserSAMLLinkStatus;

use crate::domain::state_machine::{
    StateMachineError, UserSAMLLinkState, UserSAMLLinkStateMachine,
};

/// Strongly-typed ID for `UserSAMLLink`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserSAMLLinkId(pub Uuid);

impl UserSAMLLinkId {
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

impl std::fmt::Display for UserSAMLLinkId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for UserSAMLLinkId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for UserSAMLLinkId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<UserSAMLLinkId> for Uuid {
    fn from(id: UserSAMLLinkId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for UserSAMLLinkId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for UserSAMLLinkId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSAMLLink {
    pub id: Uuid,
    pub user_id: Uuid,
    pub provider_id: Uuid,
    pub name_id: String,
    pub session_index: Option<String>,
    pub first_login_at: DateTime<Utc>,
    pub last_login_at: DateTime<Utc>,
    pub attributes: serde_json::Value,
    pub is_primary: bool,
    pub(crate) status: UserSAMLLinkStatus,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl UserSAMLLink {
    /// Create a builder for `UserSAMLLink`
    #[must_use]
    pub fn builder() -> UserSAMLLinkBuilder {
        <UserSAMLLinkBuilder as Default>::default()
    }

    /// Create a new `UserSAMLLink` with required fields
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "one parameter per required column; use builder() for a wide entity"
    )]
    pub fn new(
        user_id: Uuid,
        provider_id: Uuid,
        name_id: String,
        first_login_at: DateTime<Utc>,
        last_login_at: DateTime<Utc>,
        attributes: serde_json::Value,
        is_primary: bool,
        status: UserSAMLLinkStatus,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            provider_id,
            name_id,
            session_index: None,
            first_login_at,
            last_login_at,
            attributes,
            is_primary,
            status,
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
    pub fn typed_id(&self) -> UserSAMLLinkId {
        UserSAMLLinkId(self.id)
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

    /// Get the current status
    #[must_use]
    pub fn status(&self) -> &UserSAMLLinkStatus {
        &self.status
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `session_index` field (chainable)
    #[must_use]
    pub fn with_session_index(mut self, value: String) -> Self {
        self.session_index = Some(value);
        self
    }

    // ==========================================================
    // State Machine
    // ==========================================================

    /// Transition to a new state via the `status` state machine.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the transition is not permitted from the current state.
    /// Use this method instead of assigning `self.status` directly.
    pub fn transition_to(&mut self, new_state: UserSAMLLinkState) -> Result<(), StateMachineError> {
        let current = self.status.to_string().parse::<UserSAMLLinkState>()?;
        let mut sm = UserSAMLLinkStateMachine::from_state(current);
        sm.transition_to_state(new_state)?;
        self.status = new_state
            .to_string()
            .parse::<UserSAMLLinkStatus>()
            .map_err(StateMachineError::InvalidState)?;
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
                "provider_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.provider_id = v;
                    }
                }
                "name_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.name_id = v;
                    }
                }
                "session_index" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.session_index = v;
                    }
                }
                "first_login_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.first_login_at = v;
                    }
                }
                "last_login_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.last_login_at = v;
                    }
                }
                "attributes" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.attributes = v;
                    }
                }
                "is_primary" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.is_primary = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for UserSAMLLink {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "UserSAMLLink"
    }
}

impl backbone_core::PersistentEntity for UserSAMLLink {
    fn state_fields() -> &'static [&'static str] {
        &["status"]
    }
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] = &[
            backbone_core::Reference::new("user_id", "users", "id"),
            backbone_core::Reference::new("provider_id", "sapiens.saml_providers", "id"),
        ];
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

impl backbone_orm::EntityRepoMeta for UserSAMLLink {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("user_id".to_string(), "uuid".to_string());
        m.insert("provider_id".to_string(), "uuid".to_string());
        m.insert("status".to_string(), "user_saml_link_status".to_string());
        m.insert("first_login_at".to_string(), "timestamptz".to_string());
        m.insert("last_login_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &["name_id"]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "user" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[
            ("user", "users", "userId"),
            ("provider", "saml_providers", "providerId"),
        ]
    }
}

/// Builder for the `UserSAMLLink` entity
///
/// Provides a fluent API for constructing `UserSAMLLink` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct UserSAMLLinkBuilder {
    user_id: Option<Uuid>,
    provider_id: Option<Uuid>,
    name_id: Option<String>,
    session_index: Option<String>,
    first_login_at: Option<DateTime<Utc>>,
    last_login_at: Option<DateTime<Utc>>,
    attributes: Option<serde_json::Value>,
    is_primary: Option<bool>,
    status: Option<UserSAMLLinkStatus>,
}

impl UserSAMLLinkBuilder {
    /// Set the `user_id` field (required)
    #[must_use]
    pub fn user_id(mut self, value: Uuid) -> Self {
        self.user_id = Some(value);
        self
    }

    /// Set the `provider_id` field (required)
    #[must_use]
    pub fn provider_id(mut self, value: Uuid) -> Self {
        self.provider_id = Some(value);
        self
    }

    /// Set the `name_id` field (required)
    #[must_use]
    pub fn name_id(mut self, value: String) -> Self {
        self.name_id = Some(value);
        self
    }

    /// Set the `session_index` field (optional)
    #[must_use]
    pub fn session_index(mut self, value: String) -> Self {
        self.session_index = Some(value);
        self
    }

    /// Set the `first_login_at` field (default: the time `build_at` is given)
    #[must_use]
    pub fn first_login_at(mut self, value: DateTime<Utc>) -> Self {
        self.first_login_at = Some(value);
        self
    }

    /// Set the `last_login_at` field (default: the time `build_at` is given)
    #[must_use]
    pub fn last_login_at(mut self, value: DateTime<Utc>) -> Self {
        self.last_login_at = Some(value);
        self
    }

    /// Set the `attributes` field (default: `serde_json::Value::default()`)
    #[must_use]
    pub fn attributes(mut self, value: serde_json::Value) -> Self {
        self.attributes = Some(value);
        self
    }

    /// Set the `is_primary` field (default: `false`)
    #[must_use]
    pub fn is_primary(mut self, value: bool) -> Self {
        self.is_primary = Some(value);
        self
    }

    /// Set the `status` field (default: `UserSAMLLinkStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: UserSAMLLinkStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Build the `UserSAMLLink` entity
    ///
    /// `now` fills the time defaults no setter gave.
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build_at(self, now: DateTime<Utc>) -> Result<UserSAMLLink, String> {
        let user_id = self
            .user_id
            .ok_or_else(|| "user_id is required".to_string())?;
        let provider_id = self
            .provider_id
            .ok_or_else(|| "provider_id is required".to_string())?;
        let name_id = self
            .name_id
            .ok_or_else(|| "name_id is required".to_string())?;

        Ok(UserSAMLLink {
            id: Uuid::new_v4(),
            user_id,
            provider_id,
            name_id,
            session_index: self.session_index,
            first_login_at: self.first_login_at.unwrap_or(now),
            last_login_at: self.last_login_at.unwrap_or(now),
            attributes: self.attributes.unwrap_or_default(),
            is_primary: self.is_primary.unwrap_or(false),
            status: self.status.unwrap_or_default(),
            metadata: AuditMetadata::default(),
        })
    }
}
