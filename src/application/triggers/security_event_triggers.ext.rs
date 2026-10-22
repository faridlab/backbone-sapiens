//! The hand-written half of the triggers of `SecurityEvent` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct SecurityEventTriggersImpl;

#[async_trait]
impl SecurityEventTriggers for SecurityEventTriggersImpl {
    /// `after_create` (security_event.hook.yaml:130): `emit: SecurityEventCreatedEvent(event_id: id, event_type: event_type, severity: severity, user_id: user_id, ip_address: source_ip)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_security_event_created_event(&self, _ctx: &WriteCtx, _e: &SecurityEvent) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_resolve` (security_event.hook.yaml:135): `emit: SecurityEventResolvedEvent(event_id: id, resolved_by: resolved_by, resolution_note: resolution_note)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_resolve__emit_security_event_resolved_event(&self, _ctx: &WriteCtx, _old: &SecurityEvent, _e: &SecurityEvent) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_stale_cleanup` (security_event.hook.yaml:140): `trigger: archive_resolved_events; trigger: delete_old_events` — neither `archive_resolved_events`, `delete_old_events` exists anywhere in the module's hand code (names the declaration invented); nothing ran them under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_stale_cleanup(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_attack_detection` (security_event.hook.yaml:146): `trigger: detect_attack_patterns` — no `detect_attack_patterns` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_attack_detection(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter true` (security_event.hook.yaml): `set: resolved_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_true__set_resolved_at(&self, _ctx: &WriteCtx, _old: &SecurityEvent, _e: &SecurityEvent) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter true` (security_event.hook.yaml): `emit: SecurityEventResolvedEvent(event_id: id, resolved_by: resolved_by, resolution_note: resolution_note)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_true__emit_security_event_resolved_event(&self, _ctx: &WriteCtx, _old: &SecurityEvent, _e: &SecurityEvent) -> ServiceResult<()> {
        Ok(())
    }

}