//! The hand-written half of the triggers of `MFADevice` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct MFADeviceTriggersImpl;

#[async_trait]
impl MFADeviceTriggers for MFADeviceTriggersImpl {
    /// `after_create` (mfa_device.hook.yaml:147): `trigger: update_user_mfa_status` — no `update_user_mfa_status` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__update_user_mfa_status(&self, _ctx: &WriteCtx, _e: &MFADevice) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_status` (mfa_device.hook.yaml:154): `trigger: update_user_mfa_status` — no `update_user_mfa_status` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_status__update_user_mfa_status(&self, _ctx: &WriteCtx, _old: &MFADevice, _e: &MFADevice) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter inactive` (mfa_device.hook.yaml:20): `send_email(mfa_device_disabled, user.email)` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_inactive__send_email_mfa_device_disabled(&self, _ctx: &WriteCtx, _old: &MFADevice, _e: &MFADevice) -> ServiceResult<()> {
        Ok(())
    }

}