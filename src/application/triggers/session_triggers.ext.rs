//! The hand-written half of the triggers of `Session` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

use crate::domain::entity::SessionEndReason;
use crate::infrastructure::persistence::{SessionRepository, UserRepository};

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

    /// `before_update_status` (session.hook.yaml): `trigger: lock_account` — an
    /// ending takes the account row before the session row, as a refresh does.
    async fn before_update_status__lock_account(&self, _ctx: &WriteCtx, _old: &Session, e: &mut Session) -> ServiceResult<()> {
        lock_account(e).await
    }

    /// `before_delete` (session.hook.yaml): `trigger: lock_account`, as above.
    async fn before_delete__lock_account(&self, _ctx: &WriteCtx, e: &Session) -> ServiceResult<()> {
        lock_account(e).await
    }

    /// `after_delete` (session.hook.yaml): `trigger: end_sign_in`.
    async fn after_delete__end_sign_in(&self, _ctx: &WriteCtx, e: &Session) -> ServiceResult<()> {
        end_sign_in(e).await
    }

    /// `after_update_status`, to revoked (session.hook.yaml): `trigger: end_sign_in`.
    async fn after_update_status__end_sign_in(&self, _ctx: &WriteCtx, _old: &Session, e: &Session) -> ServiceResult<()> {
        end_sign_in(e).await
    }
}

async fn lock_account(session: &Session) -> ServiceResult<()> {
    let Some(tx) = backbone_orm::current_write_tx() else {
        return Ok(());
    };
    let mut conn = tx.conn().await;
    UserRepository::lock_for_sessions(&mut conn, session.user_id)
        .await
        .map(drop)
        .map_err(|err| ServiceError::Internal(format!("lock the session's account: {err}")))
}

/// End the whole sign-in a deleted or revoked row belongs to, on the write's own
/// transaction: ending the one row would leave the token that replaced it alive.
async fn end_sign_in(session: &Session) -> ServiceResult<()> {
    let Some(tx) = backbone_orm::current_write_tx() else {
        tracing::warn!(session_id = %session.id, "no write transaction is active; the sign-in is not ended");
        return Ok(());
    };
    let mut conn = tx.conn().await;
    SessionRepository::end_family_on_tx(
        &mut conn,
        session.user_id,
        session.family_id,
        SessionEndReason::EndedByOperator,
    )
    .await
    .map(drop)
    .map_err(|err| ServiceError::Internal(format!("end the session's sign-in: {err}")))
}
