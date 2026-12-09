use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::AuditMetadata;
use super::NotificationChannel;
use super::NotificationPriority;
use super::NotificationType;

/// Strongly-typed ID for `Notification`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NotificationId(pub Uuid);

impl NotificationId {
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

impl std::fmt::Display for NotificationId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for NotificationId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

impl From<Uuid> for NotificationId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<NotificationId> for Uuid {
    fn from(id: NotificationId) -> Self {
        id.0
    }
}

impl AsRef<Uuid> for NotificationId {
    fn as_ref(&self) -> &Uuid {
        &self.0
    }
}

impl std::ops::Deref for NotificationId {
    type Target = Uuid;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: Uuid,
    pub user_id: Uuid,
    pub notification_type: NotificationType,
    pub channel: NotificationChannel,
    pub title: String,
    pub message: String,
    pub data: Option<serde_json::Value>,
    pub is_read: bool,
    pub read_at: Option<DateTime<Utc>>,
    pub sent_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub priority: NotificationPriority,
    pub action_url: Option<String>,
    pub action_text: Option<String>,
    pub category: Option<String>,
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl Notification {
    /// Create a builder for `Notification`
    #[must_use]
    pub fn builder() -> NotificationBuilder {
        <NotificationBuilder as Default>::default()
    }

    /// Create a new `Notification` with required fields
    #[must_use]
    pub fn new(
        user_id: Uuid,
        notification_type: NotificationType,
        channel: NotificationChannel,
        title: String,
        message: String,
        is_read: bool,
        priority: NotificationPriority,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            notification_type,
            channel,
            title,
            message,
            data: None,
            is_read,
            read_at: None,
            sent_at: None,
            delivered_at: None,
            expires_at: None,
            priority,
            action_url: None,
            action_text: None,
            category: None,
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
    pub fn typed_id(&self) -> NotificationId {
        NotificationId(self.id)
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

    /// Set the `data` field (chainable)
    #[must_use]
    pub fn with_data(mut self, value: serde_json::Value) -> Self {
        self.data = Some(value);
        self
    }

    /// Set the `read_at` field (chainable)
    #[must_use]
    pub fn with_read_at(mut self, value: DateTime<Utc>) -> Self {
        self.read_at = Some(value);
        self
    }

    /// Set the `sent_at` field (chainable)
    #[must_use]
    pub fn with_sent_at(mut self, value: DateTime<Utc>) -> Self {
        self.sent_at = Some(value);
        self
    }

    /// Set the `delivered_at` field (chainable)
    #[must_use]
    pub fn with_delivered_at(mut self, value: DateTime<Utc>) -> Self {
        self.delivered_at = Some(value);
        self
    }

    /// Set the `expires_at` field (chainable)
    #[must_use]
    pub fn with_expires_at(mut self, value: DateTime<Utc>) -> Self {
        self.expires_at = Some(value);
        self
    }

    /// Set the `action_url` field (chainable)
    #[must_use]
    pub fn with_action_url(mut self, value: String) -> Self {
        self.action_url = Some(value);
        self
    }

    /// Set the `action_text` field (chainable)
    #[must_use]
    pub fn with_action_text(mut self, value: String) -> Self {
        self.action_text = Some(value);
        self
    }

    /// Set the `category` field (chainable)
    #[must_use]
    pub fn with_category(mut self, value: String) -> Self {
        self.category = Some(value);
        self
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
                "notification_type" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.notification_type = v;
                    }
                }
                "channel" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.channel = v;
                    }
                }
                "title" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.title = v;
                    }
                }
                "message" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.message = v;
                    }
                }
                "data" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.data = v;
                    }
                }
                "is_read" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.is_read = v;
                    }
                }
                "read_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.read_at = v;
                    }
                }
                "sent_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.sent_at = v;
                    }
                }
                "delivered_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.delivered_at = v;
                    }
                }
                "expires_at" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.expires_at = v;
                    }
                }
                "priority" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.priority = v;
                    }
                }
                "action_url" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.action_url = v;
                    }
                }
                "action_text" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.action_text = v;
                    }
                }
                "category" => {
                    if let Ok(v) = serde_json::from_value(value) {
                        self.category = v;
                    }
                }
                _ => {} // ignore unknown fields
            }
        }
    }
}

impl super::Entity for Notification {
    type Id = Uuid;

    fn entity_id(&self) -> &Self::Id {
        &self.id
    }

    fn entity_type() -> &'static str {
        "Notification"
    }
}

impl backbone_core::PersistentEntity for Notification {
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

impl backbone_orm::EntityRepoMeta for Notification {
    fn column_types() -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        m.insert("id".to_string(), "uuid".to_string());
        m.insert("user_id".to_string(), "uuid".to_string());
        m.insert(
            "notification_type".to_string(),
            "notification_type".to_string(),
        );
        m.insert("channel".to_string(), "notification_channel".to_string());
        m.insert("priority".to_string(), "notification_priority".to_string());
        m.insert("read_at".to_string(), "timestamptz".to_string());
        m.insert("sent_at".to_string(), "timestamptz".to_string());
        m.insert("delivered_at".to_string(), "timestamptz".to_string());
        m.insert("expires_at".to_string(), "timestamptz".to_string());
        m
    }
    fn search_fields() -> &'static [&'static str] {
        &["title", "message"]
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

/// Builder for the `Notification` entity
///
/// Provides a fluent API for constructing `Notification` instances.
/// System fields (`id`, `metadata`, timestamps) are auto-initialized.
#[derive(Debug, Clone, Default)]
pub struct NotificationBuilder {
    user_id: Option<Uuid>,
    notification_type: Option<NotificationType>,
    channel: Option<NotificationChannel>,
    title: Option<String>,
    message: Option<String>,
    data: Option<serde_json::Value>,
    is_read: Option<bool>,
    read_at: Option<DateTime<Utc>>,
    sent_at: Option<DateTime<Utc>>,
    delivered_at: Option<DateTime<Utc>>,
    expires_at: Option<DateTime<Utc>>,
    priority: Option<NotificationPriority>,
    action_url: Option<String>,
    action_text: Option<String>,
    category: Option<String>,
}

impl NotificationBuilder {
    /// Set the `user_id` field (required)
    #[must_use]
    pub fn user_id(mut self, value: Uuid) -> Self {
        self.user_id = Some(value);
        self
    }

    /// Set the `notification_type` field (required)
    #[must_use]
    pub fn notification_type(mut self, value: NotificationType) -> Self {
        self.notification_type = Some(value);
        self
    }

    /// Set the `channel` field (required)
    #[must_use]
    pub fn channel(mut self, value: NotificationChannel) -> Self {
        self.channel = Some(value);
        self
    }

    /// Set the `title` field (required)
    #[must_use]
    pub fn title(mut self, value: String) -> Self {
        self.title = Some(value);
        self
    }

    /// Set the `message` field (required)
    #[must_use]
    pub fn message(mut self, value: String) -> Self {
        self.message = Some(value);
        self
    }

    /// Set the `data` field (optional)
    #[must_use]
    pub fn data(mut self, value: serde_json::Value) -> Self {
        self.data = Some(value);
        self
    }

    /// Set the `is_read` field (default: `false`)
    #[must_use]
    pub fn is_read(mut self, value: bool) -> Self {
        self.is_read = Some(value);
        self
    }

    /// Set the `read_at` field (optional)
    #[must_use]
    pub fn read_at(mut self, value: DateTime<Utc>) -> Self {
        self.read_at = Some(value);
        self
    }

    /// Set the `sent_at` field (optional)
    #[must_use]
    pub fn sent_at(mut self, value: DateTime<Utc>) -> Self {
        self.sent_at = Some(value);
        self
    }

    /// Set the `delivered_at` field (optional)
    #[must_use]
    pub fn delivered_at(mut self, value: DateTime<Utc>) -> Self {
        self.delivered_at = Some(value);
        self
    }

    /// Set the `expires_at` field (optional)
    #[must_use]
    pub fn expires_at(mut self, value: DateTime<Utc>) -> Self {
        self.expires_at = Some(value);
        self
    }

    /// Set the `priority` field (default: `NotificationPriority::default()`)
    #[must_use]
    pub fn priority(mut self, value: NotificationPriority) -> Self {
        self.priority = Some(value);
        self
    }

    /// Set the `action_url` field (optional)
    #[must_use]
    pub fn action_url(mut self, value: String) -> Self {
        self.action_url = Some(value);
        self
    }

    /// Set the `action_text` field (optional)
    #[must_use]
    pub fn action_text(mut self, value: String) -> Self {
        self.action_text = Some(value);
        self
    }

    /// Set the `category` field (optional)
    #[must_use]
    pub fn category(mut self, value: String) -> Self {
        self.category = Some(value);
        self
    }

    /// Build the `Notification` entity
    ///
    /// # Errors
    ///
    /// Returns `Err` if any required field without a default is missing.
    pub fn build(self) -> Result<Notification, String> {
        let user_id = self
            .user_id
            .ok_or_else(|| "user_id is required".to_string())?;
        let notification_type = self
            .notification_type
            .ok_or_else(|| "notification_type is required".to_string())?;
        let channel = self
            .channel
            .ok_or_else(|| "channel is required".to_string())?;
        let title = self.title.ok_or_else(|| "title is required".to_string())?;
        let message = self
            .message
            .ok_or_else(|| "message is required".to_string())?;

        Ok(Notification {
            id: Uuid::new_v4(),
            user_id,
            notification_type,
            channel,
            title,
            message,
            data: self.data,
            is_read: self.is_read.unwrap_or(false),
            read_at: self.read_at,
            sent_at: self.sent_at,
            delivered_at: self.delivered_at,
            expires_at: self.expires_at,
            priority: self.priority.unwrap_or_default(),
            action_url: self.action_url,
            action_text: self.action_text,
            category: self.category,
            metadata: AuditMetadata::default(),
        })
    }
}
