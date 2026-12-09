use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::OrganizationMembershipStatus;

/// Strongly-typed ID for `OrganizationUser`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrganizationUserId(pub Uuid);

impl OrganizationUserId {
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

impl std::fmt::Display for OrganizationUserId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for OrganizationUserId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for OrganizationUserId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<OrganizationUserId> for Uuid {
    fn from(id: OrganizationUserId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for OrganizationUserId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for OrganizationUserId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationUser {
    pub id: Uuid,
    pub org_unit_id: Uuid,
    pub user_id: Uuid,
    pub role_id: Option<Uuid>,
    pub status: OrganizationMembershipStatus,
    pub joined_at: DateTime<Utc>,
    pub left_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl OrganizationUser {
    /// Create a builder for `OrganizationUser`
    #[must_use]
    pub fn builder() -> OrganizationUserBuilder {
        <OrganizationUserBuilder as Default>::default()
    }

    /// Create a new `OrganizationUser` with required fields
    #[must_use]
    pub fn new(
        org_unit_id: Uuid,
        user_id: Uuid,
        status: OrganizationMembershipStatus,
        joined_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            org_unit_id,
            user_id,
            role_id: None,
            status,
            joined_at,
            left_at: None,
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
    pub fn typed_id(&self) -> OrganizationUserId {
        OrganizationUserId(self.id)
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
    pub fn status(&self) -> &OrganizationMembershipStatus {
        &self.status
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `role_id` field (chainable)
    #[must_use]
    pub fn with_role_id(mut self, value: Uuid) -> Self {
        self.role_id = Some(value);
        self
    }

    /// Set the `left_at` field (chainable)
    #[must_use]
    pub fn with_left_at(mut self, value: DateTime<Utc>) -> Self {
        self.left_at = Some(value);
        self
    }

    // ==========================================================
    // Partial Update
    // ==========================================================

    /// Apply partial updates from a map of field name to JSON value
    pub fn apply_patch(&mut self, fields: std::collections::HashMap<String, serde_json::Value>) {
        for (key, value) in fields {
            match key.as_str() {
                "org_unit_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.org_unit_id = v;
                    }
                }
                "user_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.user_id = v;
                    }
                }
                "role_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.role_id = v;
                    }
                }
                "status" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.status = v;
                    }
                }
                "joined_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.joined_at = v;
                    }
                }
                "left_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.left_at = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for OrganizationUser {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "OrganizationUser"
    }
}

impl backbone_core::PersistentEntity for OrganizationUser {
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] = &[
            backbone_core::Reference::new("user_id", "users", "id"),
            backbone_core::Reference::new("role_id", "roles", "id"),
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

impl backbone_orm::EntityRepoMeta for OrganizationUser {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("org_unit_id".to_string(), "uuid".to_string());
        m.insert("user_id".to_string(), "uuid".to_string());
        m.insert("role_id".to_string(), "uuid".to_string());
        m.insert(
            "status".to_string(),
            "organization_membership_status".to_string(),
        );
        m.insert("joined_at".to_string(), "timestamptz".to_string());
        m.insert("left_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &[]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "user" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[("user", "users", "userId"), ("role", "roles", "roleId")]
    }
}

/// Builder for the `OrganizationUser` entity
///
/// Provides a fluent API for constructing `OrganizationUser` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct OrganizationUserBuilder {
    org_unit_id: Option<Uuid>,
    user_id: Option<Uuid>,
    role_id: Option<Uuid>,
    status: Option<OrganizationMembershipStatus>,
    joined_at: Option<DateTime<Utc>>,
    left_at: Option<DateTime<Utc>>,
}

impl OrganizationUserBuilder {
    /// Set the `org_unit_id` field (required)
    #[must_use]
    pub fn org_unit_id(mut self, value: Uuid) -> Self {
        self.org_unit_id = Some(value);
        self
    }

    /// Set the `user_id` field (required)
    #[must_use]
    pub fn user_id(mut self, value: Uuid) -> Self {
        self.user_id = Some(value);
        self
    }

    /// Set the `role_id` field (optional)
    #[must_use]
    pub fn role_id(mut self, value: Uuid) -> Self {
        self.role_id = Some(value);
        self
    }

    /// Set the `status` field (default: `OrganizationMembershipStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: OrganizationMembershipStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Set the `joined_at` field (default: the time `build_at` is given)
    #[must_use]
    pub fn joined_at(mut self, value: DateTime<Utc>) -> Self {
        self.joined_at = Some(value);
        self
    }

    /// Set the `left_at` field (optional)
    #[must_use]
    pub fn left_at(mut self, value: DateTime<Utc>) -> Self {
        self.left_at = Some(value);
        self
    }

    /// Build the `OrganizationUser` entity
    ///
    /// `now` fills the time defaults no setter gave.
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build_at(self, now: DateTime<Utc>) -> Result<OrganizationUser, String> {
        let org_unit_id = self
            .org_unit_id
            .ok_or_else(|| "org_unit_id is required".to_string())?;
        let user_id = self
            .user_id
            .ok_or_else(|| "user_id is required".to_string())?;

        Ok(OrganizationUser {
            id: Uuid::new_v4(),
            org_unit_id,
            user_id,
            role_id: self.role_id,
            status: self.status.unwrap_or_default(),
            joined_at: self.joined_at.unwrap_or(now),
            left_at: self.left_at,
            metadata: AuditMetadata::default(),
        })
    }
}
