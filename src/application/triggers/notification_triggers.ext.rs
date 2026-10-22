//! The hand-written half of the triggers of `Notification` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct NotificationTriggersImpl;

#[async_trait]
impl NotificationTriggers for NotificationTriggersImpl {
    /// `after_create` (notification.hook.yaml:138): `set_default_priority_based_on_type()` — no `set_default_priority_based_on_type` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__set_default_priority_based_on_type(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (notification.hook.yaml:138): `queue_for_delivery()` — no scheduler or queue is wired in the module, and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__queue_for_delivery(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (notification.hook.yaml:138): `emit: NotificationCreatedEvent(id: id, type: type, channel: channel, recipient_type: recipient_type })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_notification_created_event(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_send` (notification.hook.yaml:145): `set: sent_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_send__set_sent_at(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_send` (notification.hook.yaml:145): `set: status = 'sent'` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_send__set_status(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_send` (notification.hook.yaml:145): `update_delivery_status($context.delivery_result)` — no `update_delivery_status` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_send__update_delivery_status(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_send` (notification.hook.yaml:145): `emit: NotificationSentEvent(id: id, sent_at: now(), delivery_status: $context.delivery_status })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_send__emit_notification_sent_event(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_read` (notification.hook.yaml:153): `set: read_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_read__set_read_at(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_read` (notification.hook.yaml:153): `update_read_status()` — no `update_read_status` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_read__update_read_status(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_read` (notification.hook.yaml:153): `emit: NotificationReadEvent(id: id, read_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_read__emit_notification_read_event(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_fail` (notification.hook.yaml:160): `set: failed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_fail__set_failed_at(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_fail` (notification.hook.yaml:160): `set: status = 'failed'` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_fail__set_status(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_fail` (notification.hook.yaml:160): `store_failure_details($context.error_details)` — no `store_failure_details` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_fail__store_failure_details(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_fail` (notification.hook.yaml:160): `schedule_retry_if_applicable()` — no `schedule_retry_if_applicable` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_fail__schedule_retry_if_applicable(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_fail` (notification.hook.yaml:160): `emit: NotificationFailedEvent(id: id, error_message: $context.error_message, failed_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_fail__emit_notification_failed_event(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (notification.hook.yaml:173): `emit: NotificationDeletedEvent(id: id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__emit_notification_deleted_event(&self, _ctx: &WriteCtx, _e: &Notification) -> ServiceResult<()> {
        Ok(())
    }

}