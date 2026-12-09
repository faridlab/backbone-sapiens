// This directory's extension (hand-written; ADR-0031). The generated mod.rs (lib.rs for
// src/) pulls it in with include!, so its lines resolve against this directory.

//! The extension of `password_reset_token_repository.rs` (hand-written; ADR-0031).

#[allow(unused_imports)]
use super::*;

use chrono::{DateTime, Utc};
use uuid::Uuid;
impl PasswordResetTokenRepository {
    /// Insert a new password-reset token row.
    ///
    /// Arguments: `user_id`, `token_hash` (hashed OTP), `expires_at`, and raw
    /// `metadata` JSON value.
    pub async fn create_reset_token(
        &self,
        user_id: Uuid,
        token_hash: &str,
        expires_at: DateTime<Utc>,
        metadata: &serde_json::Value,
    ) -> Result<PasswordResetToken> {
        let id = Uuid::new_v4();
        let sql = format!(
            "INSERT INTO {TABLE_NAME} \
             (id, user_id, token_hash, expires_at, is_used, metadata) \
             VALUES ($1, $2, $3, $4, false, $5) \
             RETURNING *"
        );
        let result = sqlx::query_as::<_, PasswordResetToken>(&sql)
        .bind(id)
        .bind(user_id)
        .bind(token_hash)
        .bind(expires_at)
        .bind(metadata)
        .fetch_one(self.pool())
        .await?;
        Ok(result)
    }
    /// Find a valid (unused and not expired) password-reset token of `user_id`
    /// by its hash.
    ///
    /// The lookup is always scoped to one account: a reset code is six digits,
    /// so a lookup by hash alone would let a guessed code redeem whichever
    /// account happens to have it pending.
    ///
    /// # Errors
    /// A database error.
    pub async fn find_valid_for_user(
        &self,
        user_id: Uuid,
        token_hash: &str,
    ) -> Result<Option<PasswordResetToken>> {
        let sql = format!(
            "SELECT * FROM {TABLE_NAME} \
             WHERE user_id = $1 AND token_hash = $2 AND is_used = false AND expires_at > NOW() \
             LIMIT 1"
        );
        let result = sqlx::query_as::<_, PasswordResetToken>(&sql)
            .bind(user_id)
            .bind(token_hash)
            .fetch_optional(self.pool())
            .await?;
        Ok(result)
    }

    /// Mark every unused token of `user_id` used; answers how many it marked.
    ///
    /// # Errors
    /// A database error.
    pub async fn invalidate_unused(&self, user_id: Uuid) -> Result<u64> {
        let mut conn = self.pool().acquire().await?;
        Ok(Self::invalidate_unused_on_tx(&mut conn, user_id).await?)
    }
}

impl PasswordResetTokenRepository {
    /// [`Self::create_reset_token`], on the caller's open write transaction
    /// (the workflow steps' port; ADR-0032/0035).
    pub async fn create_reset_token_on_tx(
        conn: &mut sqlx::PgConnection,
        user_id: uuid::Uuid,
        token_hash: &str,
        expires_at: chrono::DateTime<chrono::Utc>,
        metadata: &serde_json::Value,
    ) -> Result<PasswordResetToken, sqlx::Error> {
        let id = uuid::Uuid::new_v4();
        let sql = format!(
            "INSERT INTO {TABLE_NAME} (id, user_id, token_hash, expires_at, is_used, metadata) \
             VALUES ($1, $2, $3, $4, false, $5) RETURNING *"
        );
        let row = sqlx::query_as::<_, PasswordResetToken>(&sql)
            .bind(id)
            .bind(user_id)
            .bind(token_hash)
            .bind(expires_at)
            .bind(metadata)
            .fetch_one(&mut *conn)
            .await?;
        Ok(row)
    }

    /// Mark every unused token of `user_id` used, on the caller's open write transaction;
    /// answers how many it marked.
    ///
    /// # Errors
    /// A database error.
    pub async fn invalidate_unused_on_tx(conn: &mut sqlx::PgConnection, user_id: uuid::Uuid) -> Result<u64, sqlx::Error> {
        let sql = format!("UPDATE {TABLE_NAME} SET is_used = true, used_at = NOW() WHERE user_id = $1 AND is_used = false");
        let result = sqlx::query(&sql).bind(user_id).execute(&mut *conn).await?;
        Ok(result.rows_affected())
    }
}
