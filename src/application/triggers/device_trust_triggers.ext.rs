//! The hand-written half of the triggers of `DeviceTrust` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct DeviceTrustTriggersImpl;

#[async_trait]
impl DeviceTrustTriggers for DeviceTrustTriggersImpl {
    /// `after_create` (device_trust.hook.yaml:135): `set_auto_expiry_based_on_trust_level()` — no `set_auto_expiry_based_on_trust_level` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__set_auto_expiry_based_on_trust_level(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (device_trust.hook.yaml:135): `emit: DeviceTrustedEvent(user_id: user_id, device_fingerprint: device_fingerprint, trust_level: trust_level })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_device_trusted_event(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (device_trust.hook.yaml:141): `update_last_used_at()` — no `update_last_used_at` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__update_last_used_at(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (device_trust.hook.yaml:141): `increment_usage_count()` — no `increment_usage_count` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__increment_usage_count(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (device_trust.hook.yaml:141): `update_ip_address($context.ip_address)` — no `update_ip_address` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__update_ip_address(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (device_trust.hook.yaml:141): `update_location($context.location)` — no `update_location` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__update_location(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_verify` (device_trust.hook.yaml:141): `emit: DeviceVerifiedEvent(user_id: user_id, device_fingerprint: device_fingerprint, verified_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_verify__emit_device_verified_event(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_risk_score_update` (device_trust.hook.yaml:150): `if risk_score > 0.8: require_mfa_for_device()` — no `if` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_risk_score_update__if_risk_score(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_risk_score_update` (device_trust.hook.yaml:150): `if risk_score > 0.9: revoke_device_trust()` — no `if` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_risk_score_update__if_risk_score_2(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_trust_level_change` (device_trust.hook.yaml:156): `update_expiry_based_on_new_trust_level()` — no `update_expiry_based_on_new_trust_level` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_trust_level_change__update_expiry_based_on_new_trust_level(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_trust_level_change` (device_trust.hook.yaml:156): `emit: DeviceTrustLevelChangedEvent(user_id: user_id, device_fingerprint: device_fingerprint, new_level: trust_level })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_trust_level_change__emit_device_trust_level_changed_event(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (device_trust.hook.yaml:166): `invalidate_sessions_for_device(device_fingerprint)` — no `invalidate_sessions_for_device` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__invalidate_sessions_for_device(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_delete` (device_trust.hook.yaml:166): `emit: DeviceTrustRevokedEvent(user_id: user_id, device_fingerprint: device_fingerprint, revoked_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_delete__emit_device_trust_revoked_event(&self, _ctx: &WriteCtx, _e: &DeviceTrust) -> ServiceResult<()> {
        Ok(())
    }

}