//! The hand-written half of the triggers of `UserOAuthLink` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct UserOAuthLinkTriggersImpl;

#[async_trait]
impl UserOAuthLinkTriggers for UserOAuthLinkTriggersImpl {
    /// `after_create` (user_oauth_link.hook.yaml:171): `sync_oauth_profile()` — no `sync_oauth_profile` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__sync_oauth_profile(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (user_oauth_link.hook.yaml:171): `emit: OAuthLinkCreatedEvent(link_id: id, user_id: user_id, provider: oauth_provider.provider_name, provider_user_id: provider_user_id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_o_auth_link_created_event(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_sync_enabled_true` (user_oauth_link.hook.yaml:177): `schedule_profile_sync()` — no `schedule_profile_sync` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_sync_enabled_true__schedule_profile_sync(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_is_primary_true` (user_oauth_link.hook.yaml:182): `set_other_links_as_non_primary(user_id)` — no `set_other_links_as_non_primary` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_is_primary_true__set_other_links_as_non_primary(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_is_primary_true` (user_oauth_link.hook.yaml:182): `emit: OAuthLinkMadePrimaryEvent(link_id: id, user_id: user_id, provider: oauth_provider.provider_name })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_is_primary_true__emit_o_auth_link_made_primary_event(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `before_delete` (user_oauth_link.hook.yaml:188): `validate_not_last_auth_method(user_id)` — no `validate_not_last_auth_method` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn before_delete__validate_not_last_auth_method(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (user_oauth_link.hook.yaml:193): `revoke_oauth_tokens()` — no `revoke_oauth_tokens` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__revoke_oauth_tokens(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (user_oauth_link.hook.yaml:193): `notify_oauth_link_unlinked()` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__notify_oauth_link_unlinked(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (user_oauth_link.hook.yaml:193): `emit: OAuthLinkDeletedEvent(link_id: id, user_id: user_id, provider: oauth_provider.provider_name, provider_user_id: provider_user_id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__emit_o_auth_link_deleted_event(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_sync` (user_oauth_link.hook.yaml:200): `update: last_synced = now()` — the module's flows never wrote that entity from here (no such companion-row behaviour exists in the hand code), and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_sync__update_last_synced(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_sync` (user_oauth_link.hook.yaml:200): `emit: OAuthProfileSyncedEvent(link_id: id, user_id: user_id, provider: oauth_provider.provider_name, synced_fields: $context.synced_fields })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_sync__emit_o_auth_profile_synced_event(&self, _ctx: &WriteCtx, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter pending_verification` (user_oauth_link.hook.yaml:15): `send_email(oauth_verification, user.email)` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_pending_verification__send_email_oauth_verification(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter pending_verification` (user_oauth_link.hook.yaml:15): `schedule_job(expire_verification, run_at: now() + 24.hours)` — no scheduler or queue is wired in the module, and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_pending_verification__schedule_job_expire_verification(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter active` (user_oauth_link.hook.yaml:22): `sync_oauth_profile()` — no `sync_oauth_profile` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_active__sync_oauth_profile(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter active` (user_oauth_link.hook.yaml:22): `emit: OAuthLinkCreatedEvent(link_id: id, user_id: user_id, provider: oauth_provider.provider_name, provider_user_id: provider_user_id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_active__emit_o_auth_link_created_event(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (user_oauth_link.hook.yaml:28): `revoke_oauth_tokens()` — no `revoke_oauth_tokens` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__revoke_oauth_tokens(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (user_oauth_link.hook.yaml:28): `emit: OAuthLinkDeletedEvent(link_id: id, user_id: user_id, provider: oauth_provider.provider_name, provider_user_id: provider_user_id })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__emit_o_auth_link_deleted_event(&self, _ctx: &WriteCtx, _old: &UserOAuthLink, _e: &UserOAuthLink) -> ServiceResult<()> {
        Ok(())
    }

}