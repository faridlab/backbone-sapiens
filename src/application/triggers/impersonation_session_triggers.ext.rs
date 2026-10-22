//! The hand-written half of the triggers of `ImpersonationSession` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct ImpersonationSessionTriggersImpl;

#[async_trait]
impl ImpersonationSessionTriggers for ImpersonationSessionTriggersImpl {
    /// `after_create` (impersonation_session.hook.yaml:187): `create: AuditLog(user_id: admin_id, action: 'impersonation_started', resource_type: 'user', resource_id: target_user_id.toString(), details: { reason: reason, max_duration_minutes: max_duration_minutes })` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__create_audit_log(&self, _ctx: &WriteCtx, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_end` (impersonation_session.hook.yaml:194): `create: AuditLog(user_id: admin_id, action: 'impersonation_ended', resource_type: 'user', resource_id: target_user_id.toString(), details: { duration_minutes: (ended_at - started_at).minutes, actions_performed: actions_performed })` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_end__create_audit_log(&self, _ctx: &WriteCtx, _old: &ImpersonationSession, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_expiry_check` (impersonation_session.hook.yaml:204): `trigger: expire_impersonation_sessions` — no `expire_impersonation_sessions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_expiry_check(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_warning_notification` (impersonation_session.hook.yaml:209): `trigger: notify_expiring_soon` — no `notify_expiring_soon` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_warning_notification(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter ended` (impersonation_session.hook.yaml:22): `set: ended_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_ended__set_ended_at(&self, _ctx: &WriteCtx, _old: &ImpersonationSession, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter ended` (impersonation_session.hook.yaml:22): `emit: ImpersonationEndedEvent(admin_id: admin_id, target_user_id: target_user_id, session_id: session_id, duration_minutes: (ended_at - started_at).minutes)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_ended__emit_impersonation_ended_event(&self, _ctx: &WriteCtx, _old: &ImpersonationSession, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (impersonation_session.hook.yaml:29): `set: ended_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__set_ended_at(&self, _ctx: &WriteCtx, _old: &ImpersonationSession, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (impersonation_session.hook.yaml:29): `set: termination_reason = 'Session expired'` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__set_termination_reason(&self, _ctx: &WriteCtx, _old: &ImpersonationSession, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter terminated` (impersonation_session.hook.yaml:37): `set: ended_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_terminated__set_ended_at(&self, _ctx: &WriteCtx, _old: &ImpersonationSession, _e: &ImpersonationSession) -> ServiceResult<()> {
        Ok(())
    }

}