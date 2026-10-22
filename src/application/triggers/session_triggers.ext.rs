//! The hand-written half of the triggers of `Session` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct SessionTriggersImpl;

#[async_trait]
impl SessionTriggers for SessionTriggersImpl {
    /// `scheduled_expire` (session.hook.yaml:141): `trigger: expire_sessions_batch` — no `expire_sessions_batch` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_expire(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter revoked` (session.hook.yaml:20): `set: revoked_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_revoked__set_revoked_at(&self, _ctx: &WriteCtx, _old: &Session, _e: &Session) -> ServiceResult<()> {
        Ok(())
    }

}