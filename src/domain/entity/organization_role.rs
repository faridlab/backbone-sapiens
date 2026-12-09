use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::OrganizationRoleStatus;

/// Strongly-typed ID for `OrganizationRole`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrganizationRoleId(pub Uuid);

impl OrganizationRoleId {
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

impl std::fmt::Display for OrganizationRoleId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for OrganizationRoleId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for OrganizationRoleId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<OrganizationRoleId> for Uuid {
    fn from(id: OrganizationRoleId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for OrganizationRoleId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for OrganizationRoleId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationRole {
    pub id: Uuid,
    pub org_unit_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub permissions: Option<serde_json::Value>,
    pub status: OrganizationRoleStatus,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl OrganizationRole {
    /// Create a builder for `OrganizationRole`
    #[must_use]
    pub fn builder() -> OrganizationRoleBuilder {
        <OrganizationRoleBuilder as Default>::default()
    }

    /// Create a new `OrganizationRole` with required fields
    #[must_use]
    pub fn new(org_unit_id: Uuid, name: String, status: OrganizationRoleStatus) -> Self {
        Self {
            id: Uuid::new_v4(),
            org_unit_id,
            name,
            description: None,
            permissions: None,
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
    pub fn typed_id(&self) -> OrganizationRoleId {
        OrganizationRoleId(self.id)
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
    pub fn status(&self) -> &OrganizationRoleStatus {
        &self.status
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `description` field (chainable)
    #[must_use]
    pub fn with_description(mut self, value: String) -> Self {
        self.description = Some(value);
        self
    }

    /// Set the `permissions` field (chainable)
    #[must_use]
    pub fn with_permissions(mut self, value: serde_json::Value) -> Self {
        self.permissions = Some(value);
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
                "name" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.name = v;
                    }
                }
                "description" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.description = v;
                    }
                }
                "permissions" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.permissions = v;
                    }
                }
                "status" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.status = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for OrganizationRole {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "OrganizationRole"
    }
}

impl backbone_core::PersistentEntity for OrganizationRole {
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

impl backbone_orm::EntityRepoMeta for OrganizationRole {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("org_unit_id".to_string(), "uuid".to_string());
        m.insert("status".to_string(), "organization_role_status".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &["name"]
    }
}

/// Builder for the `OrganizationRole` entity
///
/// Provides a fluent API for constructing `OrganizationRole` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct OrganizationRoleBuilder {
    org_unit_id: Option<Uuid>,
    name: Option<String>,
    description: Option<String>,
    permissions: Option<serde_json::Value>,
    status: Option<OrganizationRoleStatus>,
}

impl OrganizationRoleBuilder {
    /// Set the `org_unit_id` field (required)
    #[must_use]
    pub fn org_unit_id(mut self, value: Uuid) -> Self {
        self.org_unit_id = Some(value);
        self
    }

    /// Set the `name` field (required)
    #[must_use]
    pub fn name(mut self, value: String) -> Self {
        self.name = Some(value);
        self
    }

    /// Set the `description` field (optional)
    #[must_use]
    pub fn description(mut self, value: String) -> Self {
        self.description = Some(value);
        self
    }

    /// Set the `permissions` field (optional)
    #[must_use]
    pub fn permissions(mut self, value: serde_json::Value) -> Self {
        self.permissions = Some(value);
        self
    }

    /// Set the `status` field (default: `OrganizationRoleStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: OrganizationRoleStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Build the `OrganizationRole` entity
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build(self) -> Result<OrganizationRole, String> {
        let org_unit_id = self
            .org_unit_id
            .ok_or_else(|| "org_unit_id is required".to_string())?;
        let name = self.name.ok_or_else(|| "name is required".to_string())?;

        Ok(OrganizationRole {
            id: Uuid::new_v4(),
            org_unit_id,
            name,
            description: self.description,
            permissions: self.permissions,
            status: self.status.unwrap_or_default(),
            metadata: AuditMetadata::default(),
        })
    }
}
