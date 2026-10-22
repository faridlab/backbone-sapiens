//! The hand-written half of the triggers of `UserSAMLLink` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct UserSAMLLinkTriggersImpl;

#[async_trait]
impl UserSAMLLinkTriggers for UserSAMLLinkTriggersImpl {
    /// `after_create` (user_saml_link.hook.yaml:140): `emit: SAMLLinkCreatedEvent(user_id: user_id, provider_id: provider_id, saml_user_id: saml_user_id)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_saml_link_created_event(&self, _ctx: &WriteCtx, _e: &UserSAMLLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (user_saml_link.hook.yaml:140): `invalidate_user_auth_cache(user_id)` — no `invalidate_user_auth_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__invalidate_user_auth_cache(&self, _ctx: &WriteCtx, _e: &UserSAMLLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update` (user_saml_link.hook.yaml:146): `invalidate_user_auth_cache(user_id)` — no `invalidate_user_auth_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__invalidate_user_auth_cache(&self, _ctx: &WriteCtx, _old: &UserSAMLLink, _e: &UserSAMLLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_deactivate` (user_saml_link.hook.yaml:151): `invalidate_user_auth_cache(user_id)` — no `invalidate_user_auth_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_deactivate__invalidate_user_auth_cache(&self, _ctx: &WriteCtx, _old: &UserSAMLLink, _e: &UserSAMLLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_deactivate` (user_saml_link.hook.yaml:151): `notify(user_id, saml_link_deactivated, { provider_name: SAMLProvider.find(provider_id).name })` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_deactivate__notify_user_id(&self, _ctx: &WriteCtx, _old: &UserSAMLLink, _e: &UserSAMLLink) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_sync` (user_saml_link.hook.yaml:159): `trigger: sync_saml_user_attributes` — no `sync_saml_user_attributes` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_sync(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter active` (user_saml_link.hook.yaml:15): `emit: SAMLLinkCreatedEvent(user_id: user_id, provider_id: provider_id, saml_user_id: saml_user_id)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_active__emit_saml_link_created_event(&self, _ctx: &WriteCtx, _old: &UserSAMLLink, _e: &UserSAMLLink) -> ServiceResult<()> {
        Ok(())
    }

}