use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::OrganizationPermissionStatus;

/// Strongly-typed ID for `OrganizationPermission`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrganizationPermissionId(pub Uuid);

impl OrganizationPermissionId {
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

impl std::fmt::Display for OrganizationPermissionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for OrganizationPermissionId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for OrganizationPermissionId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<OrganizationPermissionId> for Uuid {
    fn from(id: OrganizationPermissionId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for OrganizationPermissionId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for OrganizationPermissionId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationPermission {
    pub id: Uuid,
    pub org_unit_id: Uuid,
    pub permission_id: Uuid,
    pub permission_name: Option<String>,
    pub resource_id: Option<Uuid>,
    pub resource_type: Option<String>,
    pub role_id: Option<Uuid>,
    pub granted_by: Uuid,
    pub granted_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub status: OrganizationPermissionStatus,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl OrganizationPermission {
    /// Create a builder for `OrganizationPermission`
    #[must_use]
    pub fn builder() -> OrganizationPermissionBuilder {
        <OrganizationPermissionBuilder as Default>::default()
    }

    /// Create a new `OrganizationPermission` with required fields
    #[must_use]
    pub fn new(
        org_unit_id: Uuid,
        permission_id: Uuid,
        granted_by: Uuid,
        granted_at: DateTime<Utc>,
        status: OrganizationPermissionStatus,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            org_unit_id,
            permission_id,
            permission_name: None,
            resource_id: None,
            resource_type: None,
            role_id: None,
            granted_by,
            granted_at,
            expires_at: None,
            reason: None,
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
    pub fn typed_id(&self) -> OrganizationPermissionId {
        OrganizationPermissionId(self.id)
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
    pub fn status(&self) -> &OrganizationPermissionStatus {
        &self.status
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `permission_name` field (chainable)
    #[must_use]
    pub fn with_permission_name(mut self, value: String) -> Self {
        self.permission_name = Some(value);
        self
    }

    /// Set the `resource_id` field (chainable)
    #[must_use]
    pub fn with_resource_id(mut self, value: Uuid) -> Self {
        self.resource_id = Some(value);
        self
    }

    /// Set the `resource_type` field (chainable)
    #[must_use]
    pub fn with_resource_type(mut self, value: String) -> Self {
        self.resource_type = Some(value);
        self
    }

    /// Set the `role_id` field (chainable)
    #[must_use]
    pub fn with_role_id(mut self, value: Uuid) -> Self {
        self.role_id = Some(value);
        self
    }

    /// Set the `expires_at` field (chainable)
    #[must_use]
    pub fn with_expires_at(mut self, value: DateTime<Utc>) -> Self {
        self.expires_at = Some(value);
        self
    }

    /// Set the `reason` field (chainable)
    #[must_use]
    pub fn with_reason(mut self, value: String) -> Self {
        self.reason = Some(value);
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
                "permission_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.permission_id = v;
                    }
                }
                "permission_name" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.permission_name = v;
                    }
                }
                "resource_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.resource_id = v;
                    }
                }
                "resource_type" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.resource_type = v;
                    }
                }
                "role_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.role_id = v;
                    }
                }
                "granted_by" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.granted_by = v;
                    }
                }
                "granted_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.granted_at = v;
                    }
                }
                "expires_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.expires_at = v;
                    }
                }
                "reason" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.reason = v;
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

impl super::Entity for OrganizationPermission {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "OrganizationPermission"
    }
}

impl backbone_core::PersistentEntity for OrganizationPermission {
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] = &[
            backbone_core::Reference::new("permission_id", "permissions", "id"),
            backbone_core::Reference::new("role_id", "roles", "id"),
            backbone_core::Reference::new("granted_by", "users", "id"),
            backbone_core::Reference::new("granted_by", "users", "id"),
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

impl backbone_orm::EntityRepoMeta for OrganizationPermission {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("org_unit_id".to_string(), "uuid".to_string());
        m.insert("permission_id".to_string(), "uuid".to_string());
        m.insert("resource_id".to_string(), "uuid".to_string());
        m.insert("role_id".to_string(), "uuid".to_string());
        m.insert(
            "status".to_string(),
            "organization_permission_status".to_string(),
        );
        m.insert("granted_at".to_string(), "timestamptz".to_string());
        m.insert("expires_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &[]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "granter" | "grantedByUser" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[
            ("permission", "permissions", "permissionId"),
            ("role", "roles", "roleId"),
            ("granter", "users", "grantedBy"),
            ("grantedByUser", "users", "grantedBy"),
        ]
    }
}

/// Builder for the `OrganizationPermission` entity
///
/// Provides a fluent API for constructing `OrganizationPermission` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct OrganizationPermissionBuilder {
    org_unit_id: Option<Uuid>,
    permission_id: Option<Uuid>,
    permission_name: Option<String>,
    resource_id: Option<Uuid>,
    resource_type: Option<String>,
    role_id: Option<Uuid>,
    granted_by: Option<Uuid>,
    granted_at: Option<DateTime<Utc>>,
    expires_at: Option<DateTime<Utc>>,
    reason: Option<String>,
    status: Option<OrganizationPermissionStatus>,
}

impl OrganizationPermissionBuilder {
    /// Set the `org_unit_id` field (required)
    #[must_use]
    pub fn org_unit_id(mut self, value: Uuid) -> Self {
        self.org_unit_id = Some(value);
        self
    }

    /// Set the `permission_id` field (required)
    #[must_use]
    pub fn permission_id(mut self, value: Uuid) -> Self {
        self.permission_id = Some(value);
        self
    }

    /// Set the `permission_name` field (optional)
    #[must_use]
    pub fn permission_name(mut self, value: String) -> Self {
        self.permission_name = Some(value);
        self
    }

    /// Set the `resource_id` field (optional)
    #[must_use]
    pub fn resource_id(mut self, value: Uuid) -> Self {
        self.resource_id = Some(value);
        self
    }

    /// Set the `resource_type` field (optional)
    #[must_use]
    pub fn resource_type(mut self, value: String) -> Self {
        self.resource_type = Some(value);
        self
    }

    /// Set the `role_id` field (optional)
    #[must_use]
    pub fn role_id(mut self, value: Uuid) -> Self {
        self.role_id = Some(value);
        self
    }

    /// Set the `granted_by` field (required)
    #[must_use]
    pub fn granted_by(mut self, value: Uuid) -> Self {
        self.granted_by = Some(value);
        self
    }

    /// Set the `granted_at` field (default: the time `build_at` is given)
    #[must_use]
    pub fn granted_at(mut self, value: DateTime<Utc>) -> Self {
        self.granted_at = Some(value);
        self
    }

    /// Set the `expires_at` field (optional)
    #[must_use]
    pub fn expires_at(mut self, value: DateTime<Utc>) -> Self {
        self.expires_at = Some(value);
        self
    }

    /// Set the `reason` field (optional)
    #[must_use]
    pub fn reason(mut self, value: String) -> Self {
        self.reason = Some(value);
        self
    }

    /// Set the `status` field (default: `OrganizationPermissionStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: OrganizationPermissionStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Build the `OrganizationPermission` entity
    ///
    /// `now` fills the time defaults no setter gave.
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build_at(self, now: DateTime<Utc>) -> Result<OrganizationPermission, String> {
        let org_unit_id = self
            .org_unit_id
            .ok_or_else(|| "org_unit_id is required".to_string())?;
        let permission_id = self
            .permission_id
            .ok_or_else(|| "permission_id is required".to_string())?;
        let granted_by = self
            .granted_by
            .ok_or_else(|| "granted_by is required".to_string())?;

        Ok(OrganizationPermission {
            id: Uuid::new_v4(),
            org_unit_id,
            permission_id,
            permission_name: self.permission_name,
            resource_id: self.resource_id,
            resource_type: self.resource_type,
            role_id: self.role_id,
            granted_by,
            granted_at: self.granted_at.unwrap_or(now),
            expires_at: self.expires_at,
            reason: self.reason,
            status: self.status.unwrap_or_default(),
            metadata: AuditMetadata::default(),
        })
    }
}
