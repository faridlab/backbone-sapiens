//! The hand-written half of the triggers of `ResourcePermission` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct ResourcePermissionTriggersImpl;

#[async_trait]
impl ResourcePermissionTriggers for ResourcePermissionTriggersImpl {
    /// `after_create` (resource_permission.hook.yaml:182): `invalidate_permission_cache(granted_to_user_id, granted_to_role_id)` — no `invalidate_permission_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__invalidate_permission_cache(&self, _ctx: &WriteCtx, _e: &ResourcePermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update` (resource_permission.hook.yaml:188): `invalidate_permission_cache(granted_to_user_id, granted_to_role_id)` — no `invalidate_permission_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__invalidate_permission_cache(&self, _ctx: &WriteCtx, _old: &ResourcePermission, _e: &ResourcePermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_revoke` (resource_permission.hook.yaml:193): `invalidate_permission_cache(granted_to_user_id, granted_to_role_id)` — no `invalidate_permission_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_revoke__invalidate_permission_cache(&self, _ctx: &WriteCtx, _old: &ResourcePermission, _e: &ResourcePermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_expiry_check` (resource_permission.hook.yaml:199): `trigger: expire_resource_permissions` — no `expire_resource_permissions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_expiry_check(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_expiry_notification` (resource_permission.hook.yaml:204): `trigger: notify_expiring_soon` — no `notify_expiring_soon` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_expiry_notification(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (resource_permission.hook.yaml:21): `emit: ResourcePermissionExpiredEvent(permission_id: permission_id, resource_type: resource_type, resource_id: resource_id, granted_to: granted_to_user_id ?? granted_to_role_id)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__emit_resource_permission_expired_event(&self, _ctx: &WriteCtx, _old: &ResourcePermission, _e: &ResourcePermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (resource_permission.hook.yaml:27): `emit: ResourcePermissionRevokedEvent(permission_id: permission_id, resource_type: resource_type, resource_id: resource_id, granted_to: granted_to_user_id ?? granted_to_role_id, revoked_by: $actor.id)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__emit_resource_permission_revoked_event(&self, _ctx: &WriteCtx, _old: &ResourcePermission, _e: &ResourcePermission) -> ServiceResult<()> {
        Ok(())
    }

}