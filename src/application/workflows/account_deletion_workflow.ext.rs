// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `AccountDeletion` (ADR-0035): the grace-period bookkeeping
//! in the user's metadata, the anonymizing export, the by-user cascade and the
//! final soft delete through the machine's `deactivate` verb.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, fields_of, id_of, user_of};
use super::*;

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct AccountDeletionActionsImpl {
    rt: RuntimeHandle,
}

impl AccountDeletionActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

impl AccountDeletionActionsImpl {
    /// Read a user row's metadata as a JSON map.
    async fn user_meta(&self, rt: &super::super::WorkflowRuntime, id: &str) -> ServiceResult<serde_json::Map<String, Value>> {
        let user = rt.workflows.user.get_by_id(id).await?.ok_or(ServiceError::NotFound)?;
        let value = serde_json::to_value(&user).map_err(|e| ServiceError::Internal(e.to_string()))?;
        Ok(value
            .get("metadata")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default())
    }

    /// Write the user's metadata, merged over what is stored (the module's own
    /// home for deleted_at).
    async fn set_user_meta(
        &self,
        rt: &super::super::WorkflowRuntime,
        id: &str,
        mut meta: serde_json::Map<String, Value>,
    ) -> ServiceResult<Value> {
        meta.insert("updated_at".into(), json!(chrono::Utc::now().to_rfc3339()));
        let mut fields = HashMap::new();
        fields.insert("metadata".to_string(), Value::Object(meta));
        let saved = rt.workflows.user.partial_update(id, fields).await?.ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&saved).map_err(|e| ServiceError::Internal(e.to_string()))
    }
}

/// The list+soft-delete loop over a concrete service, spelled once per entity
/// (the services are distinct types over distinct entities).
macro_rules! delete_all_for {
    ($rt:expr, $service:expr, $filters:expr) => {{
        let (rows, _) = $service.list(1, 1000, $filters).await?;
        let mut deleted = 0u64;
        for row in rows {
            let value = serde_json::to_value(&row).map_err(|e| ServiceError::Internal(e.to_string()))?;
            if let Some(id) = value.get("id").and_then(Value::as_str) {
                if $service.soft_delete(id).await? {
                    deleted += 1;
                }
            }
        }
        deleted
    }};
}

#[async_trait]
impl AccountDeletionActions for AccountDeletionActionsImpl {
    /// Record the scheduled deletion in the user's metadata (the machine has
    /// no `pending_deletion` state; metadata is where deleted_at lives).
    async fn mark_deletion_scheduled(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?.to_string();
        let scheduled_for = params.get("scheduled_for").cloned().unwrap_or(Value::Null);
        let rt = self.rt.get()?;
        let mut meta = self.user_meta(rt, &id).await?;
        meta.insert("deletion_scheduled_at".into(), scheduled_for);
        self.set_user_meta(rt, &id, meta).await
    }

    /// Clear the schedule on cancellation; the user was never deactivated.
    async fn clear_deletion_schedule(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?.to_string();
        let rt = self.rt.get()?;
        let mut meta = self.user_meta(rt, &id).await?;
        meta.remove("deletion_scheduled_at");
        self.set_user_meta(rt, &id, meta).await
    }

    /// The anonymizing export of a user's own rows, as a JSON blob (the
    /// module's tables only; the composing service's storage owns the file).
    async fn generate_data_export(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (settings, _) = rt.user_settings.list(1, 10, filters.clone()).await?;
        // The profiles table has no id column, so the generic cursor list cannot
        // read it; the repository's by-user path can.
        let profile = rt.profile_repository.find_by_user(user).await.map_err(|e| {
            ServiceError::Repository(backbone_core::RepositoryError::DatabaseError(e.to_string()))
        })?;
        let (roles, _) = rt.user_role.list(1, 100, filters.clone()).await?;
        let (permissions, _) = rt.user_permission.list(1, 100, filters.clone()).await?;
        let export = json!({
            "user_id": user.to_string(),
            "generated_at": chrono::Utc::now().to_rfc3339(),
            "settings": settings,
            "profile": profile,
            "roles": roles,
            "permissions": permissions,
        });
        Ok(json!({ "download_url": Value::Null, "data": export, "note": "the export is returned inline; a composing service stores it and rewrites download_url" }))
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

    /// Soft-delete every row of the named entity that belongs to the user.
    async fn delete_all_for_user(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let entity = params.get("entity").and_then(Value::as_str).unwrap_or_default();
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let deleted = match entity {
            "MFADevice" => delete_all_for!(rt, rt.mfa_device, filters),
            "PasswordResetToken" => delete_all_for!(rt, rt.password_reset_token, filters),
            "Session" => delete_all_for!(rt, rt.session, filters),
            "UserPermission" => delete_all_for!(rt, rt.user_permission, filters),
            "UserRole" => delete_all_for!(rt, rt.user_role, filters),
            other => return Err(ServiceError::Validation(format!("this flow deletes no rows of `{other}`"))),
        };
        Ok(json!({ "entity": entity, "deleted": deleted }))
    }

    /// Drop the user's settings row.
    async fn delete_user_settings(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (rows, _) = rt.user_settings.list(1, 10, filters).await?;
        let mut deleted = 0u64;
        for row in rows {
            let value = serde_json::to_value(&row).map_err(|e| ServiceError::Internal(e.to_string()))?;
            if let Some(id) = value.get("id").and_then(Value::as_str) {
                if rt.user_settings.soft_delete(id).await? {
                    deleted += 1;
                }
            }
        }
        Ok(json!({ "deleted": deleted }))
    }

    /// Drop the user's profile row (keyed by user_id — the repository's own
    /// path; the table has no id the generic list could sort by).
    async fn delete_profile(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let deleted = rt.profile_repository.delete_by_user(user).await
            .map_err(|e| ServiceError::Repository(backbone_core::RepositoryError::DatabaseError(e.to_string())))?;
        Ok(json!({ "deleted": deleted }))
    }

    /// The final soft delete: the machine's `deactivate` verb, plus the
    /// anonymized identity (a fresh password-hash placeholder is written by
    /// the same update; the machine's own on_enter effects apply).
    async fn soft_delete_user(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?.to_string();
        let rt = self.rt.get()?;
        let mut meta = self.user_meta(rt, &id).await?;
        meta.insert("deleted_at".into(), json!(chrono::Utc::now().to_rfc3339()));
        let mut fields = fields_of(params);
        fields.insert("metadata".to_string(), Value::Object(meta));
        fields.insert("password_hash".to_string(), Value::String(String::new()));
        fields.insert("status".to_string(), Value::String("inactive".into()));
        let moved = backbone_core::write_guard::as_transition("deactivate", rt.workflows.user.partial_update(&id, fields))
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&moved).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// Record the hard-delete intent (the composing service's scheduler owns
    /// the job; the module only logs it, as its scheduled entries do).
    async fn schedule_job(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let job = params.get("job").and_then(Value::as_str).unwrap_or("unnamed");
        let execute_at = params.get("execute_at").cloned().unwrap_or(Value::Null);
        tracing::info!(target: "backbone::workflow", job, execute_at = %execute_at, "a workflow asked the composing service's scheduler for a job");
        Ok(json!({ "job": job, "execute_at": execute_at, "scheduled": true }))
    }
}
