//! The hand-written half of the triggers of `User` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. The one piece with a living implementation — revoking a user's sessions when their account stops being trustworthy — is ported here from the module's own session-revocation helper; everything else never ran, and says so.

use super::*;
use crate::domain::entity::SessionEndReason;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct UserTriggersImpl;

#[async_trait]
impl UserTriggers for UserTriggersImpl {
    /// `after_create` (user.hook.yaml:229): `create: Profile(user_id: id, first_name: $input.first_name ?? '')` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__create_profile(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (user.hook.yaml:229): `create: UserSettings(user_id: id, theme: system, language: en, timezone: UTC)` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__create_user_settings(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_email` (user.hook.yaml:241): `set: email_verified = false` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_email__set_email_verified(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_email` (user.hook.yaml:241): `set: status = pending_verification` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_email__set_status(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_email` (user.hook.yaml:241): `trigger: invalidate_all_sessions` — ported from
    /// `SessionRepository::end_all_for_user_on_tx`: every live session of
    /// the user is revoked, on the write's own transaction.
    #[allow(unused_variables)]
    async fn after_update_email__invalidate_all_sessions(&self, ctx: &WriteCtx, old: &User, e: &User) -> ServiceResult<()> {

        // The port of `SessionRepository::end_all_for_user_on_tx`
        // (src/infrastructure/persistence/session_repository.ext.rs): the
        // repository's own revocation, run on the write's transaction so it
        // commits or rolls back with the user write that raised it.
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked = crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(&mut conn, e.id, SessionEndReason::CredentialsChanged)
                .await
                .map_err(|err| ServiceError::Internal(format!("revoke the user's sessions: {err}")))?;
            tracing::debug!(trigger = "User.after update email", user_id = %e.id, sessions = revoked, "sessions revoked in the write's transaction");
        } else {
            // Hand-fired outside a write (no transaction to join): nothing to
            // ride, so there is nothing to do here — the hand logout verb owns
            // that path's revocation.
            tracing::warn!(trigger = "User.after update email", user_id = %e.id, "no write transaction is active; the hand logout path owns revocation");
        }
        Ok(())
    }

    /// `after_update_password_hash` (user.hook.yaml:252): `trigger: invalidate_all_sessions` — ported from
    /// `SessionRepository::end_all_for_user_on_tx`: every live session of
    /// the user is revoked, on the write's own transaction.
    #[allow(unused_variables)]
    async fn after_update_password_hash__invalidate_all_sessions(&self, ctx: &WriteCtx, old: &User, e: &User) -> ServiceResult<()> {

        // The port of `SessionRepository::end_all_for_user_on_tx`
        // (src/infrastructure/persistence/session_repository.ext.rs): the
        // repository's own revocation, run on the write's transaction so it
        // commits or rolls back with the user write that raised it.
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked = crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(&mut conn, e.id, SessionEndReason::CredentialsChanged)
                .await
                .map_err(|err| ServiceError::Internal(format!("revoke the user's sessions: {err}")))?;
            tracing::debug!(trigger = "User.after update password hash", user_id = %e.id, sessions = revoked, "sessions revoked in the write's transaction");
        } else {
            // Hand-fired outside a write (no transaction to join): nothing to
            // ride, so there is nothing to do here — the hand logout verb owns
            // that path's revocation.
            tracing::warn!(trigger = "User.after update password hash", user_id = %e.id, "no write transaction is active; the hand logout path owns revocation");
        }
        Ok(())
    }

    /// `after_update_password_hash` (user.hook.yaml:252): `set: failed_login_attempts = 0` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_password_hash__set_failed_login_attempts(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_password_hash` (user.hook.yaml:252): `set: locked_until = null` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_password_hash__set_locked_until(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_password_hash` (user.hook.yaml:252): `emit: UserPasswordChangedEvent(user_id: id, reason: $context.reason)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_password_hash__emit_user_password_changed_event(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (user.hook.yaml:270): `trigger: invalidate_all_sessions` — ported from
    /// `SessionRepository::end_all_for_user_on_tx`: every live session of
    /// the user is revoked, on the write's own transaction.
    #[allow(unused_variables)]
    async fn after_delete__invalidate_all_sessions(&self, ctx: &WriteCtx, e: &User) -> ServiceResult<()> {

        // The port of `SessionRepository::end_all_for_user_on_tx`
        // (src/infrastructure/persistence/session_repository.ext.rs): the
        // repository's own revocation, run on the write's transaction so it
        // commits or rolls back with the user write that raised it.
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked = crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(&mut conn, e.id, SessionEndReason::AccountDisabled)
                .await
                .map_err(|err| ServiceError::Internal(format!("revoke the user's sessions: {err}")))?;
            tracing::debug!(trigger = "User.after delete", user_id = %e.id, sessions = revoked, "sessions revoked in the write's transaction");
        } else {
            // Hand-fired outside a write (no transaction to join): nothing to
            // ride, so there is nothing to do here — the hand logout verb owns
            // that path's revocation.
            tracing::warn!(trigger = "User.after delete", user_id = %e.id, "no write transaction is active; the hand logout path owns revocation");
        }
        Ok(())
    }

    /// `after_delete` (user.hook.yaml:270): `delete: Profile(user_id: id)` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__delete_profile(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (user.hook.yaml:270): `delete: UserSettings(user_id: id)` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__delete_user_settings(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (user.hook.yaml:270): `emit: UserDeletedEvent(user_id: id, reason: $context.deletion_reason)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__emit_user_deleted_event(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login` (user.hook.yaml:279): `set: last_login = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login__set_last_login(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login` (user.hook.yaml:279): `set: failed_login_attempts = 0` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login__set_failed_login_attempts(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login` (user.hook.yaml:279): `set: locked_until = null` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login__set_locked_until(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login` (user.hook.yaml:279): `emit: UserLoggedInEvent(user_id: id, session_id: $context.session_id, ip_address: $context.ip_address)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login__emit_user_logged_in_event(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login_failed` (user.hook.yaml:287): `set: failed_login_attempts = failed_login_attempts + 1` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login_failed__set_failed_login_attempts(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login_failed` (user.hook.yaml:287): `set: locked_until = now() + 15.minutes` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login_failed__set_locked_until(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_login_failed` (user.hook.yaml:287): `emit: LoginFailedEvent(email_or_username: $context.identifier, reason: $context.failure_reason, ip_address: $context.ip_address)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_login_failed__emit_login_failed_event(&self, _ctx: &WriteCtx, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter active` (user.hook.yaml:21): `set: email_verified = true` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_active__set_email_verified(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter inactive` (user.hook.yaml:27): `trigger: invalidate_all_sessions` — ported from
    /// `SessionRepository::end_all_for_user_on_tx`: every live session of
    /// the user is revoked, on the write's own transaction.
    #[allow(unused_variables)]
    async fn on_enter_inactive__invalidate_all_sessions(&self, ctx: &WriteCtx, old: &User, e: &User) -> ServiceResult<()> {

        // The port of `SessionRepository::end_all_for_user_on_tx`
        // (src/infrastructure/persistence/session_repository.ext.rs): the
        // repository's own revocation, run on the write's transaction so it
        // commits or rolls back with the user write that raised it.
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked = crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(&mut conn, e.id, SessionEndReason::AccountDisabled)
                .await
                .map_err(|err| ServiceError::Internal(format!("revoke the user's sessions: {err}")))?;
            tracing::debug!(trigger = "User.on enter inactive", user_id = %e.id, sessions = revoked, "sessions revoked in the write's transaction");
        } else {
            // Hand-fired outside a write (no transaction to join): nothing to
            // ride, so there is nothing to do here — the hand logout verb owns
            // that path's revocation.
            tracing::warn!(trigger = "User.on enter inactive", user_id = %e.id, "no write transaction is active; the hand logout path owns revocation");
        }
        Ok(())
    }

    /// `on_enter suspended` (user.hook.yaml:32): `trigger: invalidate_all_sessions` — ported from
    /// `SessionRepository::end_all_for_user_on_tx`: every live session of
    /// the user is revoked, on the write's own transaction.
    #[allow(unused_variables)]
    async fn on_enter_suspended__invalidate_all_sessions(&self, ctx: &WriteCtx, old: &User, e: &User) -> ServiceResult<()> {

        // The port of `SessionRepository::end_all_for_user_on_tx`
        // (src/infrastructure/persistence/session_repository.ext.rs): the
        // repository's own revocation, run on the write's transaction so it
        // commits or rolls back with the user write that raised it.
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked = crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(&mut conn, e.id, SessionEndReason::AccountDisabled)
                .await
                .map_err(|err| ServiceError::Internal(format!("revoke the user's sessions: {err}")))?;
            // A new suspension, so a workflow run that waits on an earlier one must not lift it;
            // the suspension workflow puts its own run here afterwards.
            crate::infrastructure::persistence::UserRepository::note_suspension_on_tx(&mut conn, e.id, None)
                .await
                .map_err(|err| ServiceError::Internal(format!("note a new suspension: {err}")))?;
            tracing::debug!(trigger = "User.on enter suspended", user_id = %e.id, sessions = revoked, "sessions revoked in the write's transaction");
        } else {
            // Hand-fired outside a write (no transaction to join): nothing to
            // ride, so there is nothing to do here — the hand logout verb owns
            // that path's revocation.
            tracing::warn!(trigger = "User.on enter suspended", user_id = %e.id, "no write transaction is active; the hand logout path owns revocation");
        }
        Ok(())
    }

    /// `on_enter suspended` (user.hook.yaml:32): `notify([admin], User #{username} has been suspended)` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_suspended__notify(&self, _ctx: &WriteCtx, _old: &User, _e: &User) -> ServiceResult<()> {
        Ok(())
    }

}