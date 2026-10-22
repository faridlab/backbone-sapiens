//! The hand-written half of the triggers of `OAuthProvider` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct OAuthProviderTriggersImpl;

#[async_trait]
impl OAuthProviderTriggers for OAuthProviderTriggersImpl {
    /// `after_create` (oauth_provider.hook.yaml:111): `emit: OAuthProviderCreatedEvent(provider_id: id, provider_name: provider_name })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_o_auth_provider_created_event(&self, _ctx: &WriteCtx, _e: &OAuthProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `before_delete` (oauth_provider.hook.yaml:123): `validate_no_active_links()` — no `validate_no_active_links` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn before_delete__validate_no_active_links(&self, _ctx: &WriteCtx, _e: &OAuthProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (oauth_provider.hook.yaml:128): `delete_all_user_links() if $context.force_delete == true` — no `delete_all_user_links` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__delete_all_user_links(&self, _ctx: &WriteCtx, _e: &OAuthProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (oauth_provider.hook.yaml:128): `emit: OAuthProviderDeletedEvent(provider_id: id, provider_name: provider_name })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__emit_o_auth_provider_deleted_event(&self, _ctx: &WriteCtx, _e: &OAuthProvider) -> ServiceResult<()> {
        Ok(())
    }

}