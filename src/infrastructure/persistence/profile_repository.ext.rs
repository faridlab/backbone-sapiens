// This directory's extension (hand-written; ADR-0031). The generated mod.rs (lib.rs for
// src/) pulls it in with include!, so its lines resolve against this directory.

//! The extension of `profile_repository.rs` (hand-written; ADR-0031).
//
// The profiles table is keyed by user_id (one profile per user, no id column),
// so the generic cursor list cannot read it; these are its by-user paths.

#[allow(unused_imports)]
use super::*;

// Both paths run through the framework's tenant-agnostic statement helpers, so
// they ride the connection of the caller's write transaction or request scope
// (with the fence variables the composing service set) and see that
// transaction's own rows; only with neither bound do they use the pool.

impl ProfileRepository {
    /// The one profile of `user`, if one exists.
    ///
    /// # Errors
    /// A database error, or a row that does not read as a `Profile`.
    pub async fn find_by_user(&self, user_id: uuid::Uuid) -> Result<Option<Profile>> {
        let sql = format!("SELECT * FROM {TABLE_NAME} WHERE user_id = $1");
        let row = backbone_orm::org_scope::fetch_optional_row_scoped(
            self.pool(),
            sqlx::query(&sql).bind(user_id),
        )
        .await?;
        Ok(row
            .map(|row| <Profile as sqlx::FromRow<'_, sqlx::postgres::PgRow>>::from_row(&row))
            .transpose()?)
    }

    /// Delete the profile of `user`.
    ///
    /// # Errors
    /// A database error.
    pub async fn delete_by_user(&self, user_id: uuid::Uuid) -> Result<u64> {
        let sql = format!("DELETE FROM {TABLE_NAME} WHERE user_id = $1");
        let result =
            backbone_orm::org_scope::execute_scoped(self.pool(), sqlx::query(&sql).bind(user_id))
                .await?;
        Ok(result.rows_affected())
    }
}
