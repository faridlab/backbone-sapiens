//! The hand-written half of the triggers of `Role` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct RoleTriggersImpl;

#[async_trait]
impl RoleTriggers for RoleTriggersImpl {
    /// `after_update` (role.hook.yaml:89): `emit: RoleUpdatedEvent(role_id: id, name: name, updated_fields: $changed_fields)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__emit_role_updated_event(&self, _ctx: &WriteCtx, _old: &Role, _e: &Role) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_is_default` (role.hook.yaml:94): `trigger: unset_other_default_roles` — no `unset_other_default_roles` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_is_default__unset_other_default_roles(&self, _ctx: &WriteCtx, _old: &Role, _e: &Role) -> ServiceResult<()> {
        Ok(())
    }

}