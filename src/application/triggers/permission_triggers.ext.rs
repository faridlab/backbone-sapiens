//! The hand-written half of the triggers of `Permission` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct PermissionTriggersImpl;

#[async_trait]
impl PermissionTriggers for PermissionTriggersImpl {
    /// `before_create` (permission.hook.yaml:79): `trigger: derive_resource_and_action` — no `derive_resource_and_action` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn before_create__derive_resource_and_action(&self, _ctx: &WriteCtx, _e: &mut Permission) -> ServiceResult<()> {
        Ok(())
    }

}