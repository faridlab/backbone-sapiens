// This directory's extension (hand-written; ADR-0031). The generated mod.rs (lib.rs for
// src/) pulls it in with include!, so its lines resolve against this directory.

//! The extension of `session_repository.rs` (hand-written; ADR-0031).

#[allow(unused_imports)]
use super::*;

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::domain::entity::{DeviceType, SessionEndReason};
use crate::domain::session_rotation::NewSession;
use crate::infrastructure::persistence::mfa_repository::MfaRepository;
use crate::infrastructure::persistence::UserRepository;

// Sessions are opened, rotated and ended under one lock, the account row
// (`UserRepository::lock_for_sessions`), taken before any session row. The
// `*_on_tx` methods that end sessions take it themselves; taking it twice in one
// transaction is free.
impl SessionRepository {
    /// Insert a new authentication session row and return the created session.
    ///
    /// Arguments: `user_id`, `token_hash` (hashed refresh token), `expires_at`,
    /// and raw `metadata` JSON value. `last_activity` starts at NOW() — the
    /// idle-timeout posture keys on it. The row starts a new sign-in: its
    /// `family_id` is what a host passes on as the access token's `sid`.
    pub async fn create_auth_session(
        &self,
        user_id: Uuid,
        token_hash: &str,
        expires_at: DateTime<Utc>,
        remember_me: bool,
        metadata: &serde_json::Value,
    ) -> Result<Session> {
        let id = Uuid::new_v4();
        let mut tx = self.pool().begin().await?;
        UserRepository::lock_for_sessions(&mut tx, user_id).await?;
        let session = Self::open_on_tx(
            &mut tx,
            &NewSession {
                id,
                family_id: id,
                user_id,
                token_hash,
                expires_at,
                device_type: DeviceType::Unknown,
                remember_me,
                metadata,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(session)
    }

    /// Insert a session row on the caller's transaction, which must already
    /// hold the account lock ([`UserRepository::lock_for_sessions`]) and have
    /// checked, under it, that the account may still sign in. `last_activity` is
    /// the time after the wait for that lock, so it is later than any ending the
    /// row came after.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn open_on_tx(conn: &mut PgConnection, new: &NewSession<'_>) -> Result<Session> {
        let sql = format!(
            "INSERT INTO {TABLE_NAME} \
             (id, user_id, token_hash, expires_at, remember_me, device_type, status, last_activity, metadata, family_id) \
             VALUES ($1, $2, $3, $4, $5, $6, 'active', clock_timestamp(), $7, $8) \
             RETURNING *"
        );
        let session = sqlx::query_as::<_, Session>(&sql)
            .bind(new.id)
            .bind(new.user_id)
            .bind(new.token_hash)
            .bind(new.expires_at)
            .bind(new.remember_me)
            .bind(new.device_type)
            .bind(new.metadata)
            .bind(new.family_id)
            .fetch_one(conn)
            .await?;
        Ok(session)
    }

    /// Find an active (non-revoked, non-expired) session by its token hash.
    pub async fn find_active_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>> {
        let sql = format!(
            "SELECT * FROM {TABLE_NAME} \
             WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > NOW()"
        );
        let result = sqlx::query_as::<_, Session>(&sql)
        .bind(token_hash)
        .fetch_optional(self.pool())
        .await?;
        Ok(result)
    }

    /// The account a token hash belongs to, whatever became of the token.
    ///
    /// # Errors
    /// The database error.
    pub async fn owner_of_token_hash(&self, token_hash: &str) -> Result<Option<Uuid>> {
        let sql = format!("SELECT user_id FROM {TABLE_NAME} WHERE token_hash = $1");
        Ok(sqlx::query_scalar(&sql)
            .bind(token_hash)
            .fetch_optional(self.pool())
            .await?)
    }

    /// The account and the sign-in a token hash belongs to, whatever became of
    /// the token or its row.
    ///
    /// # Errors
    /// The database error.
    pub async fn sign_in_of_token_hash(&self, token_hash: &str) -> Result<Option<(Uuid, Uuid)>> {
        let sql = format!("SELECT user_id, family_id FROM {TABLE_NAME} WHERE token_hash = $1");
        Ok(sqlx::query_as(&sql)
            .bind(token_hash)
            .fetch_optional(self.pool())
            .await?)
    }

    /// The account whose sign-in a token hash belongs to, while that sign-in is
    /// live, with the moment the token itself was spent, if it was, and the time
    /// now.
    ///
    /// # Errors
    /// The database error.
    pub async fn owner_of_live_sign_in(&self, token_hash: &str) -> Result<Option<(Uuid, Option<DateTime<Utc>>, DateTime<Utc>)>> {
        let sql = format!(
            "SELECT live.user_id, named.revoked_at, NOW() FROM {TABLE_NAME} named \
             JOIN {TABLE_NAME} live ON live.family_id = named.family_id \
             WHERE named.token_hash = $1 AND live.revoked_at IS NULL AND live.expires_at > NOW() \
             LIMIT 1"
        );
        Ok(sqlx::query_as(&sql)
            .bind(token_hash)
            .fetch_optional(self.pool())
            .await?)
    }

    /// The account of a sign-in, while the sign-in is live.
    ///
    /// # Errors
    /// The database error.
    pub async fn owner_of_live_family(&self, family_id: Uuid) -> Result<Option<Uuid>> {
        let sql = format!(
            "SELECT user_id FROM {TABLE_NAME} \
             WHERE family_id = $1 AND revoked_at IS NULL AND expires_at > NOW() LIMIT 1"
        );
        Ok(sqlx::query_scalar(&sql)
            .bind(family_id)
            .fetch_optional(self.pool())
            .await?)
    }

    /// The row a token hash names, whatever its state, with the row that
    /// superseded it and the time now. Both rows are locked: the caller holds
    /// the account lock, and a writer that does not take it still waits here.
    /// NO KEY, so a write that names one of them (an audit row) does not wait.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn read_for_rotation(
        conn: &mut PgConnection,
        token_hash: &str,
    ) -> Result<Option<(Session, Option<Session>, DateTime<Utc>)>> {
        let sql = format!("SELECT * FROM {TABLE_NAME} WHERE token_hash = $1 FOR NO KEY UPDATE");
        let Some(presented) = sqlx::query_as::<_, Session>(&sql)
            .bind(token_hash)
            .fetch_optional(&mut *conn)
            .await?
        else {
            return Ok(None);
        };
        let sql = format!("SELECT * FROM {TABLE_NAME} WHERE id = $1 FOR NO KEY UPDATE");
        let successor = sqlx::query_as::<_, Session>(&sql)
            .bind(presented.replaced_by)
            .fetch_optional(&mut *conn)
            .await?;
        // Read after the locks were granted: NOW() is the transaction's start.
        let now = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(conn)
            .await?;
        Ok(Some((presented, successor, now)))
    }

    /// Spend the live row `id` in favour of `successor`. `false`, with nothing
    /// written, when the row is no longer live.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn supersede_on_tx(
        conn: &mut PgConnection,
        id: Uuid,
        successor: Uuid,
    ) -> Result<bool> {
        let done = sqlx::query(&format!(
            "UPDATE {TABLE_NAME} \
             SET status = 'revoked', revoked_at = clock_timestamp(), replaced_by = $2, end_reason = 'rotated' \
             WHERE id = $1 AND revoked_at IS NULL"
        ))
        .bind(id)
        .bind(successor)
        .execute(conn)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Point every row that `from` replaced at `to`, which replaced `from`
    /// before anybody used it: whichever of those tokens a client is left with,
    /// one more retry within its grace finds the live one.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn repoint_on_tx(
        conn: &mut PgConnection,
        user_id: Uuid,
        from: Uuid,
        to: Uuid,
    ) -> Result<()> {
        sqlx::query(&format!(
            "UPDATE {TABLE_NAME} SET replaced_by = $3 WHERE user_id = $1 AND replaced_by = $2"
        ))
        .bind(user_id)
        .bind(from)
        .bind(to)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// End every live session of an account, recording why.
    ///
    /// Returns the number of rows ended.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_all_for_user(&self, user_id: Uuid, reason: SessionEndReason) -> Result<u64> {
        self.end_all(user_id, Some(reason)).await
    }

    /// The same as [`Self::end_all_for_user`], on the caller's open write
    /// transaction (ADR-0032/0034): the user triggers'
    /// `invalidate_all_sessions` port. An associated function on purpose —
    /// the write hooks hold no repository, only the transaction the write
    /// opened, so the revocation commits or rolls back with the user write
    /// that raised it.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_all_for_user_on_tx(
        conn: &mut PgConnection,
        user_id: Uuid,
        reason: SessionEndReason,
    ) -> Result<u64> {
        Self::end_live(conn, user_id, Scope::Account, Some(reason)).await
    }

    /// End every live session of an account but the row `keep`, after its
    /// credentials changed. The token `keep` replaced loses its retry grace, so
    /// nobody holding it can take the kept sign-in over.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_others_on_tx(
        conn: &mut PgConnection,
        user_id: Uuid,
        keep: Uuid,
        reason: SessionEndReason,
    ) -> Result<u64> {
        let ended = Self::end_live(conn, user_id, Scope::AllBut(keep), Some(reason)).await?;
        sqlx::query(&format!(
            "UPDATE {TABLE_NAME} SET end_reason = $3 WHERE user_id = $1 AND replaced_by = $2"
        ))
        .bind(user_id)
        .bind(keep)
        .bind(reason)
        .execute(conn)
        .await?;
        Ok(ended)
    }

    /// End one sign-in, recording why: every live row of its rotation family.
    ///
    /// Returns the number of rows ended.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_family(&self, family_id: Uuid, reason: SessionEndReason) -> Result<u64> {
        self.end_sign_in(family_id, Some(reason)).await
    }

    /// The same as [`Self::end_family`], on the caller's transaction.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_family_on_tx(
        conn: &mut PgConnection,
        user_id: Uuid,
        family_id: Uuid,
        reason: SessionEndReason,
    ) -> Result<u64> {
        Self::end_live(conn, user_id, Scope::Family(family_id), Some(reason)).await
    }

    /// End the sign-in a token hash belongs to, but only while that very token is
    /// live. Whether it is, is read under the account lock: a refresh that ran
    /// first has spent the token, and then nothing ends.
    ///
    /// Returns the number of rows ended.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_sign_in_of_live_token(
        &self,
        token_hash: &str,
        reason: SessionEndReason,
    ) -> Result<u64> {
        let Some(owner) = self.owner_of_token_hash(token_hash).await? else {
            return Ok(0);
        };
        let mut tx = self.pool().begin().await?;
        UserRepository::lock_for_sessions(&mut tx, owner).await?;
        let sql = format!(
            "SELECT family_id FROM {TABLE_NAME} \
             WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > clock_timestamp()"
        );
        let family: Option<Uuid> = sqlx::query_scalar(&sql)
            .bind(token_hash)
            .fetch_optional(&mut *tx)
            .await?;
        let ended = match family {
            Some(family) => Self::end_family_on_tx(&mut tx, owner, family, reason).await?,
            None => 0,
        };
        tx.commit().await?;
        Ok(ended)
    }

    /// End the sign-in a session row belongs to, recording no reason. The row
    /// may have been rotated away already: its live successor is what ends.
    pub async fn revoke_session(&self, session_id: Uuid) -> Result<()> {
        let sql = format!("SELECT family_id FROM {TABLE_NAME} WHERE id = $1");
        let family: Option<Uuid> = sqlx::query_scalar(&sql)
            .bind(session_id)
            .fetch_optional(self.pool())
            .await?;
        if let Some(family) = family {
            self.end_sign_in(family, None).await?;
        }
        Ok(())
    }

    /// [`Self::end_all_for_user`] without a recorded reason.
    pub async fn revoke_all_user_sessions(&self, user_id: Uuid) -> Result<u64> {
        self.end_all(user_id, None).await
    }

    /// [`Self::end_all_for_user_on_tx`] without a recorded reason.
    pub async fn revoke_all_user_sessions_on_tx(
        conn: &mut PgConnection,
        user_id: Uuid,
    ) -> Result<u64> {
        Self::end_live(conn, user_id, Scope::Account, None).await
    }

    /// [`Self::end_family`] without a recorded reason.
    pub async fn revoke_family(&self, family_id: Uuid) -> Result<u64> {
        self.end_sign_in(family_id, None).await
    }

    /// Find a REVOKED session by its token hash: a spent or ended token.
    pub async fn find_revoked_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>> {
        let sql = format!(
            "SELECT * FROM {TABLE_NAME} WHERE token_hash = $1 AND revoked_at IS NOT NULL"
        );
        let result = sqlx::query_as::<_, Session>(&sql)
            .bind(token_hash)
            .fetch_optional(self.pool())
            .await?;
        Ok(result)
    }

    async fn end_all(&self, user_id: Uuid, reason: Option<SessionEndReason>) -> Result<u64> {
        let mut tx = self.pool().begin().await?;
        let ended = Self::end_live(&mut tx, user_id, Scope::Account, reason).await?;
        tx.commit().await?;
        Ok(ended)
    }

    async fn end_sign_in(&self, family: Uuid, reason: Option<SessionEndReason>) -> Result<u64> {
        // A family never changes its owner, so this read needs no lock.
        let sql = format!("SELECT user_id FROM {TABLE_NAME} WHERE family_id = $1 LIMIT 1");
        let owner: Option<Uuid> = sqlx::query_scalar(&sql)
            .bind(family)
            .fetch_optional(self.pool())
            .await?;
        let Some(owner) = owner else { return Ok(0) };
        let mut tx = self.pool().begin().await?;
        let ended = Self::end_live(&mut tx, owner, Scope::Family(family), reason).await?;
        tx.commit().await?;
        Ok(ended)
    }

    /// End the live rows of `scope`, under the account lock, and with a scope
    /// wider than one sign-in the sign-ins still held for a second step. The end is stamped
    /// with the time it happens, not the start of the transaction: the wait for
    /// the lock lies between the two, and a refresh that held it issued tokens.
    async fn end_live(
        conn: &mut PgConnection,
        user_id: Uuid,
        scope: Scope,
        reason: Option<SessionEndReason>,
    ) -> Result<u64> {
        UserRepository::lock_for_sessions(&mut *conn, user_id).await?;
        let (family, keep) = match scope {
            Scope::Account => (None, None),
            Scope::AllBut(keep) => (None, Some(keep)),
            Scope::Family(family) => (Some(family), None),
        };
        let done = sqlx::query(&format!(
            "UPDATE {TABLE_NAME} \
             SET revoked_at = clock_timestamp(), status = 'revoked', end_reason = $2 \
             WHERE user_id = $1 AND revoked_at IS NULL \
               AND ($3::uuid IS NULL OR family_id = $3) AND ($4::uuid IS NULL OR id <> $4)"
        ))
        .bind(user_id)
        .bind(reason)
        .bind(family)
        .bind(keep)
        .execute(&mut *conn)
        .await?;
        // A sign-in held for its second step is one of the account's too: what
        // it proved so far is what this ending takes back.
        if family.is_none() {
            MfaRepository::end_held_sign_ins_on(conn, user_id).await?;
        }
        Ok(done.rows_affected())
    }
}

/// Which live sessions of an account an ending takes.
#[derive(Clone, Copy)]
enum Scope {
    Account,
    AllBut(Uuid),
    Family(Uuid),
}
