//! The hand-written half of the triggers of `LDAPDirectory` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct LDAPDirectoryTriggersImpl;

#[async_trait]
impl LDAPDirectoryTriggers for LDAPDirectoryTriggersImpl {
    /// `after_create` (ldap_directory.hook.yaml:167): `emit: LDAPDirectoryCreatedEvent(directory_id: id, directory_name: name, host: host})` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_ldap_directory_created_event(&self, _ctx: &WriteCtx, _e: &LDAPDirectory) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (ldap_directory.hook.yaml:167): `trigger: test_connection` — no `test_connection` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__test_connection(&self, _ctx: &WriteCtx, _e: &LDAPDirectory) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update` (ldap_directory.hook.yaml:173): `invalidate_ldap_cache(id)` — no `invalidate_ldap_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__invalidate_ldap_cache(&self, _ctx: &WriteCtx, _old: &LDAPDirectory, _e: &LDAPDirectory) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_activate` (ldap_directory.hook.yaml:178): `trigger: test_connection` — no `test_connection` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_activate__test_connection(&self, _ctx: &WriteCtx, _old: &LDAPDirectory, _e: &LDAPDirectory) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_activate` (ldap_directory.hook.yaml:178): `trigger: sync_users` — no `sync_users` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_activate__sync_users(&self, _ctx: &WriteCtx, _old: &LDAPDirectory, _e: &LDAPDirectory) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_deactivate` (ldap_directory.hook.yaml:185): `invalidate_ldap_cache(id)` — no `invalidate_ldap_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_deactivate__invalidate_ldap_cache(&self, _ctx: &WriteCtx, _old: &LDAPDirectory, _e: &LDAPDirectory) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_sync` (ldap_directory.hook.yaml:195): `trigger: sync_users` — no `sync_users` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_sync(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_connection_check` (ldap_directory.hook.yaml:201): `trigger: check_directory_connections` — no `check_directory_connections` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_connection_check(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

}