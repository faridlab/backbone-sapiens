//! The hand-written half of the triggers of `EmailVerificationToken` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct EmailVerificationTokenTriggersImpl;

#[async_trait]
impl EmailVerificationTokenTriggers for EmailVerificationTokenTriggersImpl {
    /// `after_create` (email_verification.hook.yaml:189): `schedule_job(cleanup_expired_tokens, run_at: expires_at + 1.hour)` — no scheduler or queue is wired in the module, and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__schedule_job_cleanup_expired_tokens(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (email_verification.hook.yaml:189): `emit: EmailVerificationCreatedEvent(token_id: id, user_id: user_id, email: email, type: token_type, expires_at: expires_at })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_email_verification_created_event(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `set: verified_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__set_verified_at(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `update_user(email_verified: true) if token_type == 'account_creation'` — no `update_user` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__update_user(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `send_email(email_confirmed, email) if token_type == 'account_creation'` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__send_email_email_confirmed(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `handle_email_change_workflow() if token_type == 'email_change'` — no `handle_email_change_workflow` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__handle_email_change_workflow(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `handle_password_reset_workflow() if token_type == 'password_reset'` — no `handle_password_reset_workflow` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__handle_password_reset_workflow(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `handle_account_reactivation_workflow() if token_type == 'account_reactivation'` — no `handle_account_reactivation_workflow` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__handle_account_reactivation_workflow(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `delete_expired_tokens(user_id, token_type)` — no `delete_expired_tokens` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__delete_expired_tokens(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (email_verification.hook.yaml:196): `emit: EmailVerifiedEvent(token_id: id, user_id: user_id, email: email, type: token_type, verified_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__emit_email_verified_event(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_failed_verification` (email_verification.hook.yaml:208): `set: attempts = attempts + 1` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_failed_verification__set_attempts(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_failed_verification` (email_verification.hook.yaml:208): `increment: failed_attempts on User where id == user_id` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_failed_verification__increment_failed_attempts(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_failed_verification` (email_verification.hook.yaml:208): `lock_user_if_max_attempts() if attempts >= max_attempts` — no `lock_user_if_max_attempts` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_failed_verification__lock_user_if_max_attempts(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_failed_verification` (email_verification.hook.yaml:208): `revoke_if: attempts >= max_attempts` — no `revoke_if` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_failed_verification__revoke_if(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_failed_verification` (email_verification.hook.yaml:208): `emit: EmailVerificationFailedEvent(token_id: id, user_id: user_id, attempts: attempts, ip_address: $context.ip_address, reason: $context.failure_reason })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_failed_verification__emit_email_verification_failed_event(&self, _ctx: &WriteCtx, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_expire` (email_verification.hook.yaml:218): `set: archived = true` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_expire__set_archived(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_expire` (email_verification.hook.yaml:218): `set: archived_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_expire__set_archived_at(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_expire` (email_verification.hook.yaml:218): `emit: EmailVerificationExpiredEvent(token_id: id, user_id: user_id, email: email })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_expire__emit_email_verification_expired_event(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter verified` (email_verification.hook.yaml:21): `set: verified_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_verified__set_verified_at(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter verified` (email_verification.hook.yaml:21): `update_user(email_verified: true) if token_type == 'account_creation'` — no `update_user` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_verified__update_user(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (email_verification.hook.yaml:29): `set: archived = true` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__set_archived(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (email_verification.hook.yaml:29): `set: archived_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__set_archived_at(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (email_verification.hook.yaml:36): `set: archived = true` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__set_archived(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (email_verification.hook.yaml:36): `set: archived_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__set_archived_at(&self, _ctx: &WriteCtx, _old: &EmailVerificationToken, _e: &EmailVerificationToken) -> ServiceResult<()> {
        Ok(())
    }

}