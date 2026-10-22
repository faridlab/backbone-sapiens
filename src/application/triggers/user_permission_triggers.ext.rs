//! The hand-written half of the triggers of `UserPermission` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct UserPermissionTriggersImpl;

#[async_trait]
impl UserPermissionTriggers for UserPermissionTriggersImpl {
    /// `after_create` (user_permission.hook.yaml:137): `notify([user], You have been granted permission: #{permission.name})` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__notify(&self, _ctx: &WriteCtx, _e: &UserPermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter inactive` (user_permission.hook.yaml:20): `set: revoked_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_inactive__set_revoked_at(&self, _ctx: &WriteCtx, _old: &UserPermission, _e: &UserPermission) -> ServiceResult<()> {
        Ok(())
    }

}