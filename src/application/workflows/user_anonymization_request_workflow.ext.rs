// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `UserAnonymizationRequest` (ADR-0035): the admin-only
//! authorization, the record's status writes (it carries no machine) and the
//! anonymization of the user's own rows.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, fields_of, id_of, user_email, user_has_role, user_of};
use super::*;

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct UserAnonymizationRequestActionsImpl {
    rt: RuntimeHandle,
}

impl UserAnonymizationRequestActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

impl UserAnonymizationRequestActionsImpl {
    /// Write a status (and fields) on the record through its generated
    /// service; the record has no machine, so a plain update carries it.
    async fn record_write(&self, id: &str, params: &Value) -> ServiceResult<Value> {
        let service = &self.rt.get()?.workflows.anonymization_record;
        let saved = service
            .partial_update(id, fields_of(params))
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&saved).map_err(|e| ServiceError::Internal(e.to_string()))
    }
}

#[async_trait]
impl UserAnonymizationRequestActions for UserAnonymizationRequestActionsImpl {
    /// Admins only, never the requester's own account, and a reason is
    /// required — the module's own role tables decide who is an admin.
    async fn validate_anonymization(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let requester = super::super::user_of(params, "requester_id")?;
        let target = super::super::user_of(params, "target_user_id")?;
        let reason = params.get("reason").and_then(Value::as_str).unwrap_or_default();
        let rt = self.rt.get()?;
        let (authorized, error) = if requester == target {
            (false, json!("a user cannot anonymize their own account through this flow"))
        } else if !user_has_role(rt, requester, "admin").await? {
            (false, json!("only an admin may anonymize an account"))
        } else if reason.trim().is_empty() {
            (false, json!("anonymization requires a detailed reason"))
        } else {
            (true, Value::Null)
        };
        Ok(json!({ "authorized": authorized, "error": error }))
    }

    /// The record's own status write: pending -> processing.
    async fn mark_record_processing(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let mut params = params.clone();
        if let Some(map) = params.as_object_mut() {
            map.insert("status".into(), json!("processing"));
        }
        self.record_write(&id.to_string(), &params).await
    }

    /// Anonymize the user's own rows: the profile and settings are dropped,
    /// the identity fields are overwritten, the sessions revoked. Full
    /// anonymization of every referencing table is the composing service's
    /// own sweep; this performs what this module owns.
    async fn anonymize_user(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let mut count = 0u64;

        // Drop the profile (keyed by user_id — its repository's own path) and
        // the settings rows.
        let dropped = rt.profile_repository.delete_by_user(user).await
            .map_err(|e| ServiceError::Repository(backbone_core::RepositoryError::DatabaseError(e.to_string())))?;
        count += dropped;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        {
            let (rows, _) = rt.user_settings.list(1, 10, filters).await?;
            for row in rows {
                let value = serde_json::to_value(&row).map_err(|e| ServiceError::Internal(e.to_string()))?;
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    if rt.user_settings.soft_delete(id).await? {
                        count += 1;
                    }
                }
            }
        }

        // Overwrite the identity.
        let mut fields = HashMap::new();
        fields.insert("email".to_string(), json!(format!("anonymized_{user}@anonymized.local")));
        fields.insert("username".to_string(), json!(format!("anonymized_{user}")));
        fields.insert("password_hash".to_string(), json!(""));
        rt.workflows.user.partial_update(&user.to_string(), fields).await?.ok_or(ServiceError::NotFound)?;
        count += 1;

        // Revoke the sessions on this step's transaction.
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked =
                crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(
                    &mut conn,
                    user,
                    crate::domain::entity::SessionEndReason::AccountDisabled,
                )
                    .await
                    .map_err(|e| ServiceError::Internal(format!("revoke the sessions: {e}")))?;
            count += revoked;
        }
        Ok(json!({ "count": count }))
    }

    /// The record's own status write: processing -> completed.
    async fn mark_record_completed(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let mut params = params.clone();
        if let Some(map) = params.as_object_mut() {
            map.insert("status".into(), json!("completed"));
        }
        self.record_write(&id.to_string(), &params).await
    }

    /// Revoke every session on the step's transaction (the shared repository
    /// port).
    async fn revoke_all_sessions(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        if let Some(tx) = backbone_orm::current_write_tx() {
            let mut conn = tx.conn().await;
            let revoked =
                crate::infrastructure::persistence::SessionRepository::end_all_for_user_on_tx(
                    &mut conn,
                    user,
                    crate::domain::entity::SessionEndReason::AccountDisabled,
                )
                    .await
                    .map_err(|e| ServiceError::Internal(format!("revoke the sessions: {e}")))?;
            Ok(json!({ "revoked": revoked }))
        } else {
            Err(ServiceError::Internal("no write transaction is active for the step".into()))
        }
    }

    /// The record's own status write: -> failed, carrying the error.
    async fn mark_record_failed(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let mut params = params.clone();
        if let Some(map) = params.as_object_mut() {
            map.insert("status".into(), json!("failed"));
        }
        self.record_write(&id.to_string(), &params).await
    }

    /// `has_role(user, role)` — the module's own role tables.
    async fn fn_has_role(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = args
            .first()
            .and_then(Value::as_str)
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or_else(|| ServiceError::Validation("the function names no user id".into()))?;
        let role = args.get(1).and_then(Value::as_str).unwrap_or_default();
        let rt = self.rt.get()?;
        Ok(Value::Bool(user_has_role(rt, user, role).await?))
    }

    /// `get_user_email(user)` — the module's own user table.
    async fn fn_get_user_email(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = args
            .first()
            .and_then(Value::as_str)
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or_else(|| ServiceError::Validation("the function names no user id".into()))?;
        let rt = self.rt.get()?;
        Ok(Value::String(user_email(rt, user).await?))
    }
}
