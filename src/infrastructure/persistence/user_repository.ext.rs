// This directory's extension (hand-written; ADR-0031). The generated mod.rs (lib.rs for
// src/) pulls it in with include!, so its lines resolve against this directory.

//! The extension of `user_repository.rs` (hand-written; ADR-0031).

#[allow(unused_imports)]
use super::*;

use chrono::{DateTime, Utc};
use uuid::Uuid;
/// How long a transaction waits for the account lock.
const ACCOUNT_LOCK_TIMEOUT: &str = "10s";

impl UserRepository {
    /// Find a user by email (for authentication purposes).
    ///
    /// Returns the full user row including password_hash.
    pub async fn find_by_email_for_auth(&self, email: &str) -> Result<Option<User>> {
        let result = sqlx::query_as::<_, User>(
            "SELECT * FROM users WHERE email = $1 AND metadata->>'deleted_at' IS NULL",
        )
        .bind(email)
        .fetch_optional(self.pool())
        .await?;
        Ok(result)
    }
    /// Find a live user by id (for authentication purposes): the second step
    /// of a sign-in re-reads the account the first step found, so an account
    /// locked or deactivated in between is refused there too.
    ///
    /// # Errors
    /// The database error.
    pub async fn find_by_id_for_auth(&self, user_id: Uuid) -> Result<Option<User>> {
        let result = sqlx::query_as::<_, User>(
            "SELECT * FROM users WHERE id = $1 AND metadata->>'deleted_at' IS NULL",
        )
        .bind(user_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(result)
    }
    /// Lock the account row and read it: the one lock under which a user's
    /// sessions are opened, rotated and ended. It is taken before any
    /// `sapiens.sessions` row, by everybody, so two of them never wait for each
    /// other. Rows that only reference the user can still be written meanwhile.
    ///
    /// A statement that reads or ends sessions must come after this one: in
    /// READ COMMITTED it then sees what the last holder of the lock committed.
    /// Folding both into a single statement would read the older state.
    ///
    /// The wait is limited: unless the caller has set a `lock_timeout`, the
    /// transaction gets one of [`ACCOUNT_LOCK_TIMEOUT`], so a holder that hangs
    /// costs an error and not a pool of waiting connections.
    ///
    /// `None` when there is no such row. A soft-deleted account is answered.
    ///
    /// # Errors
    /// The database error.
    pub async fn lock_for_sessions(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
    ) -> Result<Option<User>> {
        sqlx::query(
            "SELECT set_config('lock_timeout', $1, true) WHERE current_setting('lock_timeout') = '0'",
        )
        .bind(ACCOUNT_LOCK_TIMEOUT)
        .execute(&mut *conn)
        .await?;
        let user =
            sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1 FOR NO KEY UPDATE")
                .bind(user_id)
                .fetch_optional(conn)
                .await?;
        Ok(user)
    }
    /// Check whether an email address is already registered.
    pub async fn email_exists(&self, email: &str) -> Result<bool> {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM users WHERE email = $1 AND metadata->>'deleted_at' IS NULL)",
        )
        .bind(email)
        .fetch_one(self.pool())
        .await?;
        Ok(row.0)
    }
    /// Whether a live user has this username.
    ///
    /// # Errors
    /// The database error.
    pub async fn username_exists(&self, username: &str) -> Result<bool> {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM users WHERE username = $1 AND metadata->>'deleted_at' IS NULL)",
        )
        .bind(username)
        .fetch_one(self.pool())
        .await?;
        Ok(row.0)
    }
    /// Increment the failed login counter and optionally set a lock expiry.
    pub async fn increment_failed_attempts(
        &self,
        user_id: Uuid,
        lock_until: Option<DateTime<Utc>>,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE users SET failed_login_attempts = failed_login_attempts + 1, locked_until = $2 WHERE id = $1",
        )
        .bind(user_id)
        .bind(lock_until)
        .execute(self.pool())
        .await?;
        Ok(())
    }
    /// Reset the failed-login counter and record the login timestamp, after
    /// [`Self::lock_for_sessions`] on the same transaction.
    ///
    /// # Errors
    /// The database error.
    pub async fn record_successful_login_on_tx(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE users SET failed_login_attempts = 0, last_login = NOW(), locked_until = NULL WHERE id = $1",
        )
        .bind(user_id)
        .execute(conn)
        .await?;
        Ok(())
    }
    /// Return the role names assigned to a user (via user_roles → roles join).
    pub async fn lookup_user_roles(&self, user_id: Uuid) -> Vec<String> {
        let result: Result<Vec<(String,)>, _> = sqlx::query_as(
            // A revoked grant (soft-deleted user_role) or a deleted role grants nothing.
            "SELECT r.name FROM roles r JOIN user_roles ur ON r.id = ur.role_id \
             WHERE ur.user_id = $1 AND (ur.metadata->>'deleted_at') IS NULL AND (r.metadata->>'deleted_at') IS NULL",
        )
        .bind(user_id)
        .fetch_all(self.pool())
        .await;
        result.unwrap_or_default().into_iter().map(|(n,)| n).collect()
    }
    /// The roles that make a user an administrator.
    pub(crate) const ADMINISTRATOR_ROLES: [&'static str; 2] = ["ADMIN", "SUPER_ADMIN"];
    /// Whether a live user holds one of the roles `names` (in capitals). A revoked grant or a
    /// deleted role counts for nothing. Reads in the caller's write transaction when there is one.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn holds_a_role(
        pool: &PgPool,
        user_id: Uuid,
        names: &[&str],
    ) -> Result<bool, sqlx::Error> {
        let query = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM users u \
             JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id \
             WHERE u.id = $1 AND upper(r.name) = ANY($2) AND u.metadata->>'deleted_at' IS NULL \
             AND ur.metadata->>'deleted_at' IS NULL AND r.metadata->>'deleted_at' IS NULL)",
        )
        .bind(user_id)
        .bind(names);
        backbone_orm::company_scope::fetch_one_scalar_scoped(pool, query).await
    }
    /// Lock the administrator roles until the transaction ends, so that two of them never take
    /// each other for the one who is left.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn lock_administrator_roles(conn: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT 1 FROM roles WHERE upper(name) = ANY($1) ORDER BY id FOR NO KEY UPDATE")
            .bind(&Self::ADMINISTRATOR_ROLES[..])
            .execute(conn)
            .await?;
        Ok(())
    }
    /// Whether the user is an administrator and no other administrator can sign in.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn is_last_administrator_on_tx(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "WITH administrators AS (SELECT u.id, u.status FROM users u \
                 JOIN user_roles ur ON ur.user_id = u.id JOIN roles r ON r.id = ur.role_id \
                 WHERE upper(r.name) = ANY($2) AND u.metadata->>'deleted_at' IS NULL \
                 AND ur.metadata->>'deleted_at' IS NULL AND r.metadata->>'deleted_at' IS NULL) \
             SELECT EXISTS (SELECT 1 FROM administrators WHERE id = $1) \
                AND NOT EXISTS (SELECT 1 FROM administrators WHERE id <> $1 AND status = 'active')",
        )
        .bind(user_id)
        .bind(&Self::ADMINISTRATOR_ROLES[..])
        .fetch_one(conn)
        .await
    }
    /// Note which run of the suspension workflow suspended the user, or `None` for a suspension
    /// made without it, so that an earlier run does not take the suspension for its own.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn note_suspension_on_tx(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
        run: Option<Uuid>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE users SET metadata = metadata || jsonb_build_object('suspended_by_run', $2::uuid) WHERE id = $1",
        )
        .bind(user_id)
        .bind(run)
        .execute(conn)
        .await?;
        Ok(())
    }
    /// Whether the user is live, is suspended, and was suspended by `run`, the event that started
    /// a run of the suspension workflow.
    ///
    /// A suspension made before runs were noted carries no note at all. It belongs to the last
    /// run that suspended the user.
    ///
    /// # Errors
    /// The database error.
    pub(crate) async fn is_suspended_by_run_on_tx(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
        run: Uuid,
    ) -> Result<bool, sqlx::Error> {
        let own: Option<bool> = sqlx::query_scalar(
            "SELECT CASE WHEN u.metadata ? 'suspended_by_run' \
                 THEN u.metadata->>'suspended_by_run' IS NOT DISTINCT FROM $2::text \
                 ELSE $2 IS NOT DISTINCT FROM (SELECT i.trigger_event_id \
                     FROM sapiens.bb_workflow_instances i \
                     JOIN sapiens.bb_workflow_steps s ON s.instance_id = i.id \
                     WHERE i.workflow = 'UserSuspension' AND lower(i.context->>'user_id') = u.id::text \
                     AND s.step = 'suspend_user' AND s.outcome = 'ok' \
                     ORDER BY s.finished_at DESC LIMIT 1) END \
             FROM users u \
             WHERE u.id = $1 AND u.status = 'suspended' AND u.metadata->>'deleted_at' IS NULL",
        )
        .bind(user_id)
        .bind(run)
        .fetch_optional(conn)
        .await?;
        Ok(own.unwrap_or(false))
    }
    /// Retrieve the raw metadata JSON blob for a user.
    ///
    /// Returns an empty object `{}` if the user has no metadata or is not found.
    pub async fn get_user_metadata_raw(&self, user_id: Uuid) -> Result<serde_json::Value> {
        let row: Option<(serde_json::Value,)> =
            sqlx::query_as("SELECT metadata FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_optional(self.pool())
                .await?;
        Ok(row.map(|(v,)| v).unwrap_or_else(|| serde_json::json!({})))
    }
    /// Update a user's username.
    pub async fn update_username(&self, user_id: Uuid, username: &str) -> Result<()> {
        sqlx::query("UPDATE users SET username = $2 WHERE id = $1")
            .bind(user_id)
            .bind(username)
            .execute(self.pool())
            .await?;
        Ok(())
    }
    /// Merge (shallow-patch) arbitrary JSON into the user's metadata column.
    pub async fn merge_metadata(&self, user_id: Uuid, metadata: &serde_json::Value) -> Result<()> {
        sqlx::query(
            "UPDATE users SET metadata = COALESCE(metadata, '{}'::jsonb) || $2 WHERE id = $1",
        )
        .bind(user_id)
        .bind(metadata)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Note in the user's metadata when the account will be deleted, or with `None` take the note
    /// away, on the caller's open write transaction. Answers whether there is such a user.
    ///
    /// # Errors
    /// A database error.
    pub async fn note_deletion_schedule_on_tx(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
        scheduled_for: Option<&str>,
    ) -> Result<bool, sqlx::Error> {
        let sql = format!(
            "UPDATE {TABLE_NAME} SET metadata = CASE WHEN $2::text IS NULL \
             THEN metadata - 'deletion_scheduled_at' \
             ELSE metadata || jsonb_build_object('deletion_scheduled_at', $2::text) END \
             WHERE id = $1"
        );
        let noted = sqlx::query(&sql).bind(user_id).bind(scheduled_for).execute(&mut *conn).await?;
        Ok(noted.rows_affected() > 0)
    }

    /// Mark the account deleted and take its password away, on the caller's open write
    /// transaction. Answers whether there is such a user.
    ///
    /// # Errors
    /// A database error.
    pub async fn mark_deleted_on_tx(conn: &mut sqlx::PgConnection, user_id: Uuid) -> Result<bool, sqlx::Error> {
        let sql = format!(
            "UPDATE {TABLE_NAME} SET password_hash = '', \
             metadata = metadata || jsonb_build_object('deleted_at', now()) WHERE id = $1"
        );
        let marked = sqlx::query(&sql).bind(user_id).execute(&mut *conn).await?;
        Ok(marked.rows_affected() > 0)
    }

    /// The e-mail address of user `user_id`, read on `conn` (a write transaction's connection,
    /// so the read sees that transaction's rows and fence); `None` when the row is not there
    /// or not visible to it.
    ///
    /// # Errors
    /// A database error.
    pub async fn email_on_tx(conn: &mut sqlx::PgConnection, user_id: Uuid) -> Result<Option<String>> {
        let email = sqlx::query_scalar::<_, String>(&format!("SELECT email FROM {TABLE_NAME} WHERE id = $1"))
            .bind(user_id)
            .fetch_optional(&mut *conn)
            .await?;
        Ok(email)
    }
}
