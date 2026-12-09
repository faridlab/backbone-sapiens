use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::ResourcePermissionStatus;

use crate::domain::state_machine::{
    ResourcePermissionState, ResourcePermissionStateMachine, StateMachineError,
};

/// Strongly-typed ID for `ResourcePermission`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResourcePermissionId(pub Uuid);

impl ResourcePermissionId {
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

impl std::fmt::Display for ResourcePermissionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for ResourcePermissionId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for ResourcePermissionId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<ResourcePermissionId> for Uuid {
    fn from(id: ResourcePermissionId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for ResourcePermissionId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for ResourcePermissionId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourcePermission {
    pub id: Uuid,
    pub permission_id: Uuid,
    pub resource_type: String,
    pub resource_id: String,
    pub granted_to_user_id: Option<Uuid>,
    pub granted_to_role_id: Option<Uuid>,
    pub granted_by: Uuid,
    pub granted_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub(crate) status: ResourcePermissionStatus,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl ResourcePermission {
    /// Create a builder for `ResourcePermission`
    #[must_use]
    pub fn builder() -> ResourcePermissionBuilder {
        <ResourcePermissionBuilder as Default>::default()
    }

    /// Create a new `ResourcePermission` with required fields
    #[must_use]
    pub fn new(
        permission_id: Uuid,
        resource_type: String,
        resource_id: String,
        granted_by: Uuid,
        granted_at: DateTime<Utc>,
        status: ResourcePermissionStatus,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            permission_id,
            resource_type,
            resource_id,
            granted_to_user_id: None,
            granted_to_role_id: None,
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
    pub fn typed_id(&self) -> ResourcePermissionId {
        ResourcePermissionId(self.id)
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
    pub fn status(&self) -> &ResourcePermissionStatus {
        &self.status
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `granted_to_user_id` field (chainable)
    #[must_use]
    pub fn with_granted_to_user_id(mut self, value: Uuid) -> Self {
        self.granted_to_user_id = Some(value);
        self
    }

    /// Set the `granted_to_role_id` field (chainable)
    #[must_use]
    pub fn with_granted_to_role_id(mut self, value: Uuid) -> Self {
        self.granted_to_role_id = Some(value);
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
    // State Machine
    // ==========================================================

    /// Transition to a new state via the `status` state machine.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the transition is not permitted from the current state.
    /// Use this method instead of assigning `self.status` directly.
    pub fn transition_to(
        &mut self,
        new_state: ResourcePermissionState,
    ) -> Result<(), StateMachineError> {
        let current = self.status.to_string().parse::<ResourcePermissionState>()?;
        let mut sm = ResourcePermissionStateMachine::from_state(current);
        sm.transition_to_state(new_state)?;
        self.status = new_state
            .to_string()
            .parse::<ResourcePermissionStatus>()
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
                "permission_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.permission_id = v;
                    }
                }
                "resource_type" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.resource_type = v;
                    }
                }
                "resource_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.resource_id = v;
                    }
                }
                "granted_to_user_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.granted_to_user_id = v;
                    }
                }
                "granted_to_role_id" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.granted_to_role_id = v;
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
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for ResourcePermission {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "ResourcePermission"
    }
}

impl backbone_core::PersistentEntity for ResourcePermission {
    fn state_fields() -> &'static [&'static str] {
        &["status"]
    }
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] = &[
            backbone_core::Reference::new("permission_id", "permissions", "id"),
            backbone_core::Reference::new("granted_to_user_id", "users", "id"),
            backbone_core::Reference::new("granted_to_role_id", "roles", "id"),
            backbone_core::Reference::new("granted_by", "users", "id"),
            backbone_core::Reference::new("granted_to_user_id", "users", "id"),
            backbone_core::Reference::new("granted_to_role_id", "roles", "id"),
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

impl backbone_orm::EntityRepoMeta for ResourcePermission {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("permission_id".to_string(), "uuid".to_string());
        m.insert("granted_to_user_id".to_string(), "uuid".to_string());
        m.insert("granted_to_role_id".to_string(), "uuid".to_string());
        m.insert(
            "status".to_string(),
            "resource_permission_status".to_string(),
        );
        m.insert("granted_at".to_string(), "timestamptz".to_string());
        m.insert("expires_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &["resource_type", "resource_id"]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "grantedUser" | "granter" | "grantedToUser" | "grantedByUser" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[
            ("permission", "permissions", "permissionId"),
            ("grantedUser", "users", "grantedToUserId"),
            ("grantedRole", "roles", "grantedToRoleId"),
            ("granter", "users", "grantedBy"),
            ("grantedToUser", "users", "grantedToUserId"),
            ("grantedToRole", "roles", "grantedToRoleId"),
            ("grantedByUser", "users", "grantedBy"),
        ]
    }
}

/// Builder for the `ResourcePermission` entity
///
/// Provides a fluent API for constructing `ResourcePermission` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct ResourcePermissionBuilder {
    permission_id: Option<Uuid>,
    resource_type: Option<String>,
    resource_id: Option<String>,
    granted_to_user_id: Option<Uuid>,
    granted_to_role_id: Option<Uuid>,
    granted_by: Option<Uuid>,
    granted_at: Option<DateTime<Utc>>,
    expires_at: Option<DateTime<Utc>>,
    reason: Option<String>,
    status: Option<ResourcePermissionStatus>,
}

impl ResourcePermissionBuilder {
    /// Set the `permission_id` field (required)
    #[must_use]
    pub fn permission_id(mut self, value: Uuid) -> Self {
        self.permission_id = Some(value);
        self
    }

    /// Set the `resource_type` field (required)
    #[must_use]
    pub fn resource_type(mut self, value: String) -> Self {
        self.resource_type = Some(value);
        self
    }

    /// Set the `resource_id` field (required)
    #[must_use]
    pub fn resource_id(mut self, value: String) -> Self {
        self.resource_id = Some(value);
        self
    }

    /// Set the `granted_to_user_id` field (optional)
    #[must_use]
    pub fn granted_to_user_id(mut self, value: Uuid) -> Self {
        self.granted_to_user_id = Some(value);
        self
    }

    /// Set the `granted_to_role_id` field (optional)
    #[must_use]
    pub fn granted_to_role_id(mut self, value: Uuid) -> Self {
        self.granted_to_role_id = Some(value);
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

    /// Set the `status` field (default: `ResourcePermissionStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: ResourcePermissionStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Build the `ResourcePermission` entity
    ///
    /// `now` fills the time defaults no setter gave.
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build_at(self, now: DateTime<Utc>) -> Result<ResourcePermission, String> {
        let permission_id = self
            .permission_id
            .ok_or_else(|| "permission_id is required".to_string())?;
        let resource_type = self
            .resource_type
            .ok_or_else(|| "resource_type is required".to_string())?;
        let resource_id = self
            .resource_id
            .ok_or_else(|| "resource_id is required".to_string())?;
        let granted_by = self
            .granted_by
            .ok_or_else(|| "granted_by is required".to_string())?;

        Ok(ResourcePermission {
            id: Uuid::new_v4(),
            permission_id,
            resource_type,
            resource_id,
            granted_to_user_id: self.granted_to_user_id,
            granted_to_role_id: self.granted_to_role_id,
            granted_by,
            granted_at: self.granted_at.unwrap_or(now),
            expires_at: self.expires_at,
            reason: self.reason,
            status: self.status.unwrap_or_default(),
            metadata: AuditMetadata::default(),
        })
    }
}
