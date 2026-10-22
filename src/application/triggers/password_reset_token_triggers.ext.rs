//! The hand-written half of the triggers of `PasswordResetToken` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct PasswordResetTokenTriggersImpl;

#[async_trait]
impl PasswordResetTokenTriggers for PasswordResetTokenTriggersImpl {
    /// `after_create` (password_reset_token.hook.yaml:133): `send_email(password_reset, user.email, { reset_link: $context.reset_url, expires_in: '1 hour' })` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__send_email_password_reset(&self, _ctx: &WriteCtx, _e: &PasswordResetToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_is_used` (password_reset_token.hook.yaml:138): `trigger: invalidate_other_reset_tokens` — no `invalidate_other_reset_tokens` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_is_used__invalidate_other_reset_tokens(&self, _ctx: &WriteCtx, _old: &PasswordResetToken, _e: &PasswordResetToken) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_cleanup` (password_reset_token.hook.yaml:144): `trigger: cleanup_expired_tokens(hours: 24)` — no `cleanup_expired_tokens(hours: 24)` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_cleanup(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter true` (password_reset_token.hook.yaml): `set: used_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_true__set_used_at(&self, _ctx: &WriteCtx, _old: &PasswordResetToken, _e: &PasswordResetToken) -> ServiceResult<()> {
        Ok(())
    }

}