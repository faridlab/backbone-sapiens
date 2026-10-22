// This directory's extension (hand-written; ADR-0031). The generated mod.rs (lib.rs for
// src/) pulls it in with include!, so its lines resolve against this directory.

//! The extension of `profile_repository.rs` (hand-written; ADR-0031).
//
// The profiles table is keyed by user_id (one profile per user, no id column),
// so the generic cursor list cannot read it; these are its by-user paths.

#[allow(unused_imports)]
use super::*;

impl ProfileRepository {
    /// The one profile of `user`, if one exists.
    pub async fn find_by_user(&self, user_id: uuid::Uuid) -> Result<Option<Profile>> {
        let sql = format!("SELECT * FROM {TABLE_NAME} WHERE user_id = $1");
        let row = sqlx::query_as::<_, Profile>(&sql)
            .bind(user_id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row)
    }

    /// Delete the profile of `user`.
    pub async fn delete_by_user(&self, user_id: uuid::Uuid) -> Result<u64> {
        let sql = format!("DELETE FROM {TABLE_NAME} WHERE user_id = $1");
        let result = sqlx::query(&sql).bind(user_id).execute(self.pool()).await?;
        Ok(result.rows_affected())
    }
}
