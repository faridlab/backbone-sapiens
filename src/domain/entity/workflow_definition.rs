use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::TriggerType;
use super::WorkflowDefinitionStatus;
use super::WorkflowType;

/// Strongly-typed ID for `WorkflowDefinition`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkflowDefinitionId(pub Uuid);

impl WorkflowDefinitionId {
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

impl std::fmt::Display for WorkflowDefinitionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for WorkflowDefinitionId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for WorkflowDefinitionId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<WorkflowDefinitionId> for Uuid {
    fn from(id: WorkflowDefinitionId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for WorkflowDefinitionId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for WorkflowDefinitionId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowDefinition {
    pub id: Uuid,
    pub name: String,
    pub workflow_type: WorkflowType,
    pub description: Option<String>,
    pub trigger_type: TriggerType,
    pub trigger_config: Option<serde_json::Value>,
    pub status: WorkflowDefinitionStatus,
    pub timeout_minutes: Option<i32>,
    pub max_retries: i32,
    pub created_by: Uuid,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl WorkflowDefinition {
    /// Create a builder for `WorkflowDefinition`
    #[must_use]
    pub fn builder() -> WorkflowDefinitionBuilder {
        <WorkflowDefinitionBuilder as Default>::default()
    }

    /// Create a new `WorkflowDefinition` with required fields
    #[must_use]
    pub fn new(
        name: String,
        workflow_type: WorkflowType,
        trigger_type: TriggerType,
        status: WorkflowDefinitionStatus,
        max_retries: i32,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            workflow_type,
            description: None,
            trigger_type,
            trigger_config: None,
            status,
            timeout_minutes: None,
            max_retries,
            created_by: Uuid::default(),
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
    pub fn typed_id(&self) -> WorkflowDefinitionId {
        WorkflowDefinitionId(self.id)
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
    pub fn status(&self) -> &WorkflowDefinitionStatus {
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

    /// Set the `trigger_config` field (chainable)
    #[must_use]
    pub fn with_trigger_config(mut self, value: serde_json::Value) -> Self {
        self.trigger_config = Some(value);
        self
    }

    /// Set the `timeout_minutes` field (chainable)
    #[must_use]
    pub fn with_timeout_minutes(mut self, value: i32) -> Self {
        self.timeout_minutes = Some(value);
        self
    }

    // ==========================================================
    // Partial Update
    // ==========================================================

    /// Apply partial updates from a map of field name to JSON value
    pub fn apply_patch(&mut self, fields: std::collections::HashMap<String, serde_json::Value>) {
        for (key, value) in fields {
            match key.as_str() {
                "name" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.name = v;
                    }
                }
                "workflow_type" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.workflow_type = v;
                    }
                }
                "description" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.description = v;
                    }
                }
                "trigger_type" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.trigger_type = v;
                    }
                }
                "trigger_config" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.trigger_config = v;
                    }
                }
                "status" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.status = v;
                    }
                }
                "timeout_minutes" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.timeout_minutes = v;
                    }
                }
                "max_retries" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.max_retries = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for WorkflowDefinition {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "WorkflowDefinition"
    }
}

impl backbone_core::PersistentEntity for WorkflowDefinition {
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] =
            &[backbone_core::Reference::new("created_by", "users", "id")];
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

impl backbone_orm::EntityRepoMeta for WorkflowDefinition {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("workflow_type".to_string(), "workflow_type".to_string());
        m.insert("trigger_type".to_string(), "trigger_type".to_string());
        m.insert(
            "status".to_string(),
            "workflow_definition_status".to_string(),
        );
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &["name"]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "createdByUser" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[("createdByUser", "users", "createdBy")]
    }
}

/// Builder for the `WorkflowDefinition` entity
///
/// Provides a fluent API for constructing `WorkflowDefinition` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct WorkflowDefinitionBuilder {
    name: Option<String>,
    workflow_type: Option<WorkflowType>,
    description: Option<String>,
    trigger_type: Option<TriggerType>,
    trigger_config: Option<serde_json::Value>,
    status: Option<WorkflowDefinitionStatus>,
    timeout_minutes: Option<i32>,
    max_retries: Option<i32>,
}

impl WorkflowDefinitionBuilder {
    /// Set the `name` field (required)
    #[must_use]
    pub fn name(mut self, value: String) -> Self {
        self.name = Some(value);
        self
    }

    /// Set the `workflow_type` field (required)
    #[must_use]
    pub fn workflow_type(mut self, value: WorkflowType) -> Self {
        self.workflow_type = Some(value);
        self
    }

    /// Set the `description` field (optional)
    #[must_use]
    pub fn description(mut self, value: String) -> Self {
        self.description = Some(value);
        self
    }

    /// Set the `trigger_type` field (required)
    #[must_use]
    pub fn trigger_type(mut self, value: TriggerType) -> Self {
        self.trigger_type = Some(value);
        self
    }

    /// Set the `trigger_config` field (optional)
    #[must_use]
    pub fn trigger_config(mut self, value: serde_json::Value) -> Self {
        self.trigger_config = Some(value);
        self
    }

    /// Set the `status` field (default: `WorkflowDefinitionStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: WorkflowDefinitionStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Set the `timeout_minutes` field (optional)
    #[must_use]
    pub fn timeout_minutes(mut self, value: i32) -> Self {
        self.timeout_minutes = Some(value);
        self
    }

    /// Set the `max_retries` field (default: `3`)
    #[must_use]
    pub fn max_retries(mut self, value: i32) -> Self {
        self.max_retries = Some(value);
        self
    }

    /// Build the `WorkflowDefinition` entity
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build(self) -> Result<WorkflowDefinition, String> {
        let name = self.name.ok_or_else(|| "name is required".to_string())?;
        let workflow_type = self
            .workflow_type
            .ok_or_else(|| "workflow_type is required".to_string())?;
        let trigger_type = self
            .trigger_type
            .ok_or_else(|| "trigger_type is required".to_string())?;

        Ok(WorkflowDefinition {
            id: Uuid::new_v4(),
            name,
            workflow_type,
            description: self.description,
            trigger_type,
            trigger_config: self.trigger_config,
            status: self.status.unwrap_or_default(),
            timeout_minutes: self.timeout_minutes,
            max_retries: self.max_retries.unwrap_or(3),
            created_by: Uuid::default(),
            metadata: AuditMetadata::default(),
        })
    }
}
