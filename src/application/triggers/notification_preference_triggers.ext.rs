//! The hand-written half of the triggers of `NotificationPreference` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct NotificationPreferenceTriggersImpl;

#[async_trait]
impl NotificationPreferenceTriggers for NotificationPreferenceTriggersImpl {
    /// `after_update` (notification_preference.hook.yaml:98): `invalidate_notification_cache(user_id)` — no `invalidate_notification_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__invalidate_notification_cache(&self, _ctx: &WriteCtx, _old: &NotificationPreference, _e: &NotificationPreference) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_disable` (notification_preference.hook.yaml:103): `notify(user_id, notifications_disabled, { reason: $context.reason })` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_disable__notify_user_id(&self, _ctx: &WriteCtx, _old: &NotificationPreference, _e: &NotificationPreference) -> ServiceResult<()> {
        Ok(())
    }

}