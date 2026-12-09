use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::DataExportFormat;
use super::DataExportStatus;

use crate::domain::state_machine::{DataExportState, DataExportStateMachine, StateMachineError};

/// Strongly-typed ID for `DataExport`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DataExportId(pub Uuid);

impl DataExportId {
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

impl std::fmt::Display for DataExportId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for DataExportId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for DataExportId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<DataExportId> for Uuid {
    fn from(id: DataExportId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for DataExportId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for DataExportId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataExport {
    pub id: Uuid,
    pub user_id: Uuid,
    pub requested_by: Uuid,
    pub requested_at: DateTime<Utc>,
    pub(crate) status: DataExportStatus,
    pub file_path: Option<String>,
    pub file_url: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub record_count: Option<i32>,
    pub format: DataExportFormat,
    pub justification: Option<String>,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl DataExport {
    /// Create a builder for `DataExport`
    #[must_use]
    pub fn builder() -> DataExportBuilder {
        <DataExportBuilder as Default>::default()
    }

    /// Create a new `DataExport` with required fields
    #[must_use]
    pub fn new(
        user_id: Uuid,
        requested_by: Uuid,
        requested_at: DateTime<Utc>,
        status: DataExportStatus,
        expires_at: DateTime<Utc>,
        format: DataExportFormat,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            requested_by,
            requested_at,
            status,
            file_path: None,
            file_url: None,
            expires_at,
            completed_at: None,
            record_count: None,
            format,
            justification: None,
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
    pub fn typed_id(&self) -> DataExportId {
        DataExportId(self.id)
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
    pub fn status(&self) -> &DataExportStatus {
        &self.status
    }

    // ==========================================================
    // Fluent Setters (with_* for optional fields)
    // ==========================================================

    /// Set the `file_path` field (chainable)
    #[must_use]
    pub fn with_file_path(mut self, value: String) -> Self {
        self.file_path = Some(value);
        self
    }

    /// Set the `file_url` field (chainable)
    #[must_use]
    pub fn with_file_url(mut self, value: String) -> Self {
        self.file_url = Some(value);
        self
    }

    /// Set the `completed_at` field (chainable)
    #[must_use]
    pub fn with_completed_at(mut self, value: DateTime<Utc>) -> Self {
        self.completed_at = Some(value);
        self
    }

    /// Set the `record_count` field (chainable)
    #[must_use]
    pub fn with_record_count(mut self, value: i32) -> Self {
        self.record_count = Some(value);
        self
    }

    /// Set the `justification` field (chainable)
    #[must_use]
    pub fn with_justification(mut self, value: String) -> Self {
        self.justification = Some(value);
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
    pub fn transition_to(&mut self, new_state: DataExportState) -> Result<(), StateMachineError> {
        let current = self.status.to_string().parse::<DataExportState>()?;
        let mut sm = DataExportStateMachine::from_state(current);
        sm.transition_to_state(new_state)?;
        self.status = new_state
            .to_string()
            .parse::<DataExportStatus>()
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
                "requested_by" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.requested_by = v;
                    }
                }
                "requested_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.requested_at = v;
                    }
                }
                "file_path" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.file_path = v;
                    }
                }
                "file_url" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.file_url = v;
                    }
                }
                "expires_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.expires_at = v;
                    }
                }
                "completed_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.completed_at = v;
                    }
                }
                "record_count" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.record_count = v;
                    }
                }
                "format" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.format = v;
                    }
                }
                "justification" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.justification = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for DataExport {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "DataExport"
    }
}

impl backbone_core::PersistentEntity for DataExport {
    fn state_fields() -> &'static [&'static str] {
        &["status"]
    }
    fn references() -> &'static [backbone_core::Reference] {
        const REFERENCES: &[backbone_core::Reference] = &[
            backbone_core::Reference::new("user_id", "users", "id"),
            backbone_core::Reference::new("requested_by", "users", "id"),
            backbone_core::Reference::new("requested_by", "users", "id"),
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

impl backbone_orm::EntityRepoMeta for DataExport {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("user_id".to_string(), "uuid".to_string());
        m.insert("status".to_string(), "data_export_status".to_string());
        m.insert("format".to_string(), "data_export_format".to_string());
        m.insert("requested_at".to_string(), "timestamptz".to_string());
        m.insert("expires_at".to_string(), "timestamptz".to_string());
        m.insert("completed_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &[]
    }
    fn relation_secret_fields(relation: &str) -> &'static [&'static str] {
        match relation {
            "user" | "requester" | "requestedByUser" => &["passwordHash"],
            _ => &[],
        }
    }
    fn relations() -> &'static [(&'static str, &'static str, &'static str)] {
        &[
            ("user", "users", "userId"),
            ("requester", "users", "requestedBy"),
            ("requestedByUser", "users", "requestedBy"),
        ]
    }
}

/// Builder for the `DataExport` entity
///
/// Provides a fluent API for constructing `DataExport` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct DataExportBuilder {
    user_id: Option<Uuid>,
    requested_by: Option<Uuid>,
    requested_at: Option<DateTime<Utc>>,
    status: Option<DataExportStatus>,
    file_path: Option<String>,
    file_url: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    record_count: Option<i32>,
    format: Option<DataExportFormat>,
    justification: Option<String>,
}

impl DataExportBuilder {
    /// Set the `user_id` field (required)
    #[must_use]
    pub fn user_id(mut self, value: Uuid) -> Self {
        self.user_id = Some(value);
        self
    }

    /// Set the `requested_by` field (required)
    #[must_use]
    pub fn requested_by(mut self, value: Uuid) -> Self {
        self.requested_by = Some(value);
        self
    }

    /// Set the `requested_at` field (default: the time `build_at` is given)
    #[must_use]
    pub fn requested_at(mut self, value: DateTime<Utc>) -> Self {
        self.requested_at = Some(value);
        self
    }

    /// Set the `status` field (default: `DataExportStatus::default()`)
    #[must_use]
    pub fn status(mut self, value: DataExportStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Set the `file_path` field (optional)
    #[must_use]
    pub fn file_path(mut self, value: String) -> Self {
        self.file_path = Some(value);
        self
    }

    /// Set the `file_url` field (optional)
    #[must_use]
    pub fn file_url(mut self, value: String) -> Self {
        self.file_url = Some(value);
        self
    }

    /// Set the `expires_at` field (required)
    #[must_use]
    pub fn expires_at(mut self, value: DateTime<Utc>) -> Self {
        self.expires_at = Some(value);
        self
    }

    /// Set the `completed_at` field (optional)
    #[must_use]
    pub fn completed_at(mut self, value: DateTime<Utc>) -> Self {
        self.completed_at = Some(value);
        self
    }

    /// Set the `record_count` field (optional)
    #[must_use]
    pub fn record_count(mut self, value: i32) -> Self {
        self.record_count = Some(value);
        self
    }

    /// Set the `format` field (default: `DataExportFormat::default()`)
    #[must_use]
    pub fn format(mut self, value: DataExportFormat) -> Self {
        self.format = Some(value);
        self
    }

    /// Set the `justification` field (optional)
    #[must_use]
    pub fn justification(mut self, value: String) -> Self {
        self.justification = Some(value);
        self
    }

    /// Build the `DataExport` entity
    ///
    /// `now` fills the time defaults no setter gave.
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build_at(self, now: DateTime<Utc>) -> Result<DataExport, String> {
        let user_id = self
            .user_id
            .ok_or_else(|| "user_id is required".to_string())?;
        let requested_by = self
            .requested_by
            .ok_or_else(|| "requested_by is required".to_string())?;
        let expires_at = self
            .expires_at
            .ok_or_else(|| "expires_at is required".to_string())?;

        Ok(DataExport {
            id: Uuid::new_v4(),
            user_id,
            requested_by,
            requested_at: self.requested_at.unwrap_or(now),
            status: self.status.unwrap_or_default(),
            file_path: self.file_path,
            file_url: self.file_url,
            expires_at,
            completed_at: self.completed_at,
            record_count: self.record_count,
            format: self.format.unwrap_or_default(),
            justification: self.justification,
            metadata: AuditMetadata::default(),
        })
    }
}
