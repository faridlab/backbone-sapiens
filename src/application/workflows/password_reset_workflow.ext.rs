// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `PasswordReset` (ADR-0035): thin ports of the repositories
//! the hand auth verbs already use, so the event-started twin performs exactly
//! what `AuthService::forgot_password` / `reset_password` perform.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::runtime;
use super::*;

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Null)
}

#[derive(Default)]
pub struct PasswordResetActionsImpl;

#[async_trait]
impl PasswordResetActions for PasswordResetActionsImpl {
    /// Mark every unused password-reset token of the user used (the same
    /// invalidation `reset_password` performs on the presented token).
    async fn invalidate_tokens(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = super::super::user_of(params, "user_id")?;
        let rt = runtime()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (tokens, _) = rt.password_reset_token.list(1, 100, filters).await?;
        let mut invalidated = 0u64;
        for token in tokens {
            let row = serde_json::to_value(&token).map_err(|e| ServiceError::Internal(e.to_string()))?;
            let id = row.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
            if row.get("is_used").and_then(Value::as_bool).unwrap_or(true) || id.is_empty() {
                continue;
            }
            let mut fields = HashMap::new();
            fields.insert("is_used".to_string(), Value::Bool(true));
            fields.insert("used_at".to_string(), json!(chrono::Utc::now().to_rfc3339()));
            if rt.password_reset_token.partial_update(&id, fields).await?.is_some() {
                invalidated += 1;
            }
        }
        Ok(json!({ "invalidated": invalidated }))
    }

    /// Mint a reset token: a fresh OTP, its hash stored exactly as
    /// `create_reset_token` stores it, answered with the token and a URL the
    /// caller can build on.
    async fn generate_token(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = super::super::user_of(params, "user_id")?;
        let expires_in_minutes = params.get("expires_in").and_then(|v| v.as_str()).unwrap_or("60m");
        let minutes: i64 = expires_in_minutes
            .trim_end_matches(['m', 'h', 'd'])
            .parse()
            .unwrap_or(60);
        let hours = expires_in_minutes.ends_with('h');
        let days = expires_in_minutes.ends_with('d');
        let minutes = if days { minutes * 24 * 60 } else if hours { minutes * 60 } else { minutes };
        let otp = crate::infrastructure::auth::crypto::generate_otp();
        let hash = crate::infrastructure::auth::crypto::hash_token(&otp);
        let expires = chrono::Utc::now() + chrono::Duration::minutes(minutes);
        let rt = runtime()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        // The repository's own insert, on the step's transaction (the same
        // shape the hand verb uses).
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let now = chrono::Utc::now();
            let metadata = serde_json::json!({ "created_at": now.to_rfc3339(), "updated_at": now.to_rfc3339() });
            crate::infrastructure::persistence::PasswordResetTokenRepository::create_reset_token_on_tx(
                &mut conn, user, &hash, expires, &metadata,
            )
            .await
            .map_err(|e| ServiceError::Internal(format!("store the reset token: {e}")))?;
        } else {
            return Err(ServiceError::Internal("no write transaction is active for the step".into()));
        }
        Ok(json!({ "token": otp, "url": format!("/reset-password?token={otp}"), "expires_at": expires.to_rfc3339() }))
    }

    /// Revoke every session of the user on the step's transaction — the
    /// repository method the user triggers already share.
    async fn revoke_all_sessions(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = super::super::user_of(params, "user_id")?;
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked =
                crate::infrastructure::persistence::SessionRepository::revoke_all_user_sessions_on_tx(&mut conn, user)
                    .await
                    .map_err(|e| ServiceError::Internal(format!("revoke the sessions: {e}")))?;
            Ok(json!({ "revoked": revoked }))
        } else {
            Err(ServiceError::Internal("no write transaction is active for the step".into()))
        }
    }
}
