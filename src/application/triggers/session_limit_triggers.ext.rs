//! The hand-written half of the triggers of `SessionLimit` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct SessionLimitTriggersImpl;

#[async_trait]
impl SessionLimitTriggers for SessionLimitTriggersImpl {
    /// `after_update_max_sessions` (session_limit.hook.yaml:97): `trigger: revoke_excess_sessions` — no `revoke_excess_sessions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_max_sessions__revoke_excess_sessions(&self, _ctx: &WriteCtx, _old: &SessionLimit, _e: &SessionLimit) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_enforce_limit` (session_limit.hook.yaml:103): `trigger: revoke_excess_sessions` — no `revoke_excess_sessions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_enforce_limit__revoke_excess_sessions(&self, _ctx: &WriteCtx, _old: &SessionLimit, _e: &SessionLimit) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_session_cleanup` (session_limit.hook.yaml:113): `trigger: cleanup_stale_sessions` — no `cleanup_stale_sessions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_session_cleanup(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

}