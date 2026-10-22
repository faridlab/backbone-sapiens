//! The hand-written half of the triggers of `BackupCode` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct BackupCodeTriggersImpl;

#[async_trait]
impl BackupCodeTriggers for BackupCodeTriggersImpl {
    /// `after_create_batch` (backup_code.hook.yaml:117): `send_email(backup_codes_generated, user.email)` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create_batch__send_email_backup_codes_generated(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create_batch` (backup_code.hook.yaml:117): `emit: BackupCodesGeneratedEvent(user_id: user_id, batch_id: batch_id, code_count: count(BackupCode, batch_id == batch_id) })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create_batch__emit_backup_codes_generated_event(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `set: is_used = true` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__set_is_used(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `set: used_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__set_used_at(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `set: used_ip_address = $context.ip_address` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__set_used_ip_address(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `set: used_user_agent = $context.user_agent` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__set_used_user_agent(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `increment: usage_count in User where id == user_id` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__increment_usage_count(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `update: last_mfa_used = now() in User where id == user_id` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__update_last_mfa_used(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `emit: BackupCodeUsedEvent(code_id: id, user_id: user_id, batch_id: batch_id, code_index: code_index, used_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__emit_backup_code_used_event(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (backup_code.hook.yaml:123): `regenerate_if_needed(batch_id)` — no `regenerate_if_needed` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__regenerate_if_needed(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_regenerate` (backup_code.hook.yaml:135): `invalidate_old_codes($context.old_batch_id)` — no `invalidate_old_codes` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_regenerate__invalidate_old_codes(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_regenerate` (backup_code.hook.yaml:135): `emit: BackupCodesRegeneratedEvent(user_id: user_id, old_batch_id: $context.old_batch_id, new_batch_id: batch_id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_regenerate__emit_backup_codes_regenerated_event(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete_batch` (backup_code.hook.yaml:145): `emit: BackupCodesDeletedEvent(user_id: user_id, batch_id: batch_id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete_batch__emit_backup_codes_deleted_event(&self, _ctx: &WriteCtx, _e: &BackupCode) -> ServiceResult<()> {
        Ok(())
    }

}