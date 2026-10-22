//! The hand-written half of the triggers of `SAMLProvider` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct SAMLProviderTriggersImpl;

#[async_trait]
impl SAMLProviderTriggers for SAMLProviderTriggersImpl {
    /// `after_update` (saml_provider.hook.yaml:141): `invalidate_saml_cache(id)` — no `invalidate_saml_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__invalidate_saml_cache(&self, _ctx: &WriteCtx, _old: &SAMLProvider, _e: &SAMLProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_activate` (saml_provider.hook.yaml:146): `test_saml_connection(id)` — no `test_saml_connection` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_activate__test_saml_connection(&self, _ctx: &WriteCtx, _old: &SAMLProvider, _e: &SAMLProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_deactivate` (saml_provider.hook.yaml:152): `invalidate_saml_cache(id)` — no `invalidate_saml_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_deactivate__invalidate_saml_cache(&self, _ctx: &WriteCtx, _old: &SAMLProvider, _e: &SAMLProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_deactivate` (saml_provider.hook.yaml:152): `revoke_all_saml_sessions(id)` — no `revoke_all_saml_sessions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_deactivate__revoke_all_saml_sessions(&self, _ctx: &WriteCtx, _old: &SAMLProvider, _e: &SAMLProvider) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_metadata_refresh` (saml_provider.hook.yaml:158): `trigger: refresh_provider_metadata` — no `refresh_provider_metadata` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_metadata_refresh(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_certificate_check` (saml_provider.hook.yaml:164): `trigger: check_expiring_certificates` — no `check_expiring_certificates` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_certificate_check(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

}