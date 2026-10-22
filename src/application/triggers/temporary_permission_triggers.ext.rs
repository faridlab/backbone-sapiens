//! The hand-written half of the triggers of `TemporaryPermission` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct TemporaryPermissionTriggersImpl;

#[async_trait]
impl TemporaryPermissionTriggers for TemporaryPermissionTriggersImpl {
    /// `after_revoke` (temporary_permission.hook.yaml:170): `invalidate_permission_cache(user_id)` — no `invalidate_permission_cache` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_revoke__invalidate_permission_cache(&self, _ctx: &WriteCtx, _old: &TemporaryPermission, _e: &TemporaryPermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_revoke` (temporary_permission.hook.yaml:170): `notify(user_id, temporary_permission_revoked, { permission_id: permission_id, reason: $context.revocation_reason })` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_revoke__notify_user_id(&self, _ctx: &WriteCtx, _old: &TemporaryPermission, _e: &TemporaryPermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_expiry_check` (temporary_permission.hook.yaml:176): `trigger: expire_temporary_permissions` — no `expire_temporary_permissions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_expiry_check(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_expiry_notification` (temporary_permission.hook.yaml:181): `trigger: notify_expiring_soon` — no `notify_expiring_soon` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_expiry_notification(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter active` (temporary_permission.hook.yaml:20): `set: effective_from = effective_from ?? now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_active__set_effective_from(&self, _ctx: &WriteCtx, _old: &TemporaryPermission, _e: &TemporaryPermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (temporary_permission.hook.yaml:26): `set: revoked_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__set_revoked_at(&self, _ctx: &WriteCtx, _old: &TemporaryPermission, _e: &TemporaryPermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter expired` (temporary_permission.hook.yaml:26): `set: status = expired` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_expired__set_status(&self, _ctx: &WriteCtx, _old: &TemporaryPermission, _e: &TemporaryPermission) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (temporary_permission.hook.yaml:34): `set: revoked_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__set_revoked_at(&self, _ctx: &WriteCtx, _old: &TemporaryPermission, _e: &TemporaryPermission) -> ServiceResult<()> {
        Ok(())
    }

}