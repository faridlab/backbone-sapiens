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

use super::super::{RuntimeHandle, fields_of, id_of, step_tx, user_has_role, user_of, uuid_arg};
use super::*;
use crate::domain::entity::UserStatus;
use crate::application::service::DeviceTrustKeyService;
use crate::infrastructure::persistence::{EmailVerificationTokenRepository, UserRepository};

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
    /// Write or clear the note of the scheduled deletion, on the step's transaction: `metadata`
    /// is a column the generic service refuses to change.
    async fn note_schedule(&self, params: &Value, scheduled_for: Option<&str>) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let tx = step_tx()?;
        let mut conn = tx.conn().await;
        let noted = UserRepository::note_deletion_schedule_on_tx(&mut conn, id, scheduled_for)
            .await
            .map_err(|e| ServiceError::Internal(format!("note the scheduled deletion: {e}")))?;
        if !noted {
            return Err(ServiceError::NotFound);
        }
        Ok(json!({ "id": id }))
    }
}

/// The list+soft-delete loop over a concrete service, spelled once per entity
/// (the services are distinct types over distinct entities). A list answers one
/// page of at most 100 rows, so it goes on until a page deletes nothing.
macro_rules! delete_all_for {
    ($rt:expr, $service:expr, $filters:expr) => {{
        let mut deleted = 0u64;
        loop {
            let (rows, _) = $service.list(1, 100, $filters.clone()).await?;
            let before = deleted;
            for row in rows {
                let value = serde_json::to_value(&row).map_err(|e| ServiceError::Internal(e.to_string()))?;
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    if $service.soft_delete(id).await? {
                        deleted += 1;
                    }
                }
            }
            if deleted == before {
                break deleted;
            }
        }
    }};
}

#[async_trait]
impl AccountDeletionActions for AccountDeletionActionsImpl {
    /// Record the scheduled deletion in the user's metadata (the machine has
    /// no `pending_deletion` state; metadata is where deleted_at lives).
    async fn mark_deletion_scheduled(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let scheduled_for = params
            .get("scheduled_for")
            .and_then(Value::as_str)
            .ok_or_else(|| ServiceError::Validation("the step names no scheduled_for".into()))?;
        self.note_schedule(params, Some(scheduled_for)).await
    }

    /// Clear the schedule on cancellation; the user was never deactivated.
    async fn clear_deletion_schedule(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        self.note_schedule(params, None).await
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

    /// Delete every row of the named entity that belongs to the user. Codes and device keys are
    /// removed for good: the one holds the address, the other still trusts a device.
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
            "EmailVerificationToken" => {
                let tx = step_tx()?;
                let mut conn = tx.conn().await;
                EmailVerificationTokenRepository::delete_all_for_user_on_tx(&mut conn, user)
                    .await
                    .map_err(|e| ServiceError::Internal(format!("delete the verification codes: {e}")))?
            }
            "DeviceTrustKey" => {
                let tx = step_tx()?;
                let mut conn = tx.conn().await;
                DeviceTrustKeyService::delete_all_for_user_on_tx(&mut conn, user)
                    .await
                    .map_err(|e| ServiceError::Internal(format!("delete the device keys: {e}")))?
            }
            other => return Err(ServiceError::Validation(format!("this flow deletes no rows of `{other}`"))),
        };
        Ok(json!({ "entity": entity, "deleted": deleted }))
    }

    /// Take the user's roles away, unless this is the last administrator: then nothing is
    /// written, and the answer says so. Two administrators who go at the same moment are asked
    /// one after the other.
    async fn revoke_user_roles(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let last = {
            let tx = step_tx()?;
            let mut conn = tx.conn().await;
            UserRepository::lock_administrator_roles(&mut conn)
                .await
                .map_err(|e| ServiceError::Internal(format!("lock the administrator roles: {e}")))?;
            UserRepository::is_last_administrator_on_tx(&mut conn, user)
                .await
                .map_err(|e| ServiceError::Internal(format!("look for another administrator: {e}")))?
        };
        let rt = self.rt.get()?;
        let filters = HashMap::from([("user_id".to_string(), user.to_string())]);
        let deleted = if last { 0 } else { delete_all_for!(rt, rt.user_role, filters) };
        Ok(json!({ "last_administrator": last, "deleted": deleted }))
    }

    /// `same_user(a, b)`: whether both name the same user, however the ids are written.
    async fn fn_same_user(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let first = uuid_arg(args, 0);
        Ok(Value::Bool(first.is_some() && first == uuid_arg(args, 1)))
    }

    /// `has_role(user, role)`: the module's own role tables. Nobody, or a text that is no id,
    /// holds no role.
    async fn fn_has_role(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let Some(user) = uuid_arg(args, 0) else {
            return Ok(Value::Bool(false));
        };
        let role = args.get(1).and_then(Value::as_str).unwrap_or_default();
        Ok(Value::Bool(user_has_role(self.rt.get()?, user, role).await?))
    }

    /// `is_last_administrator(user)`.
    async fn fn_is_last_administrator(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = uuid_arg(args, 0)
            .ok_or_else(|| ServiceError::Validation("the function names no user id".into()))?;
        let tx = step_tx()?;
        let mut conn = tx.conn().await;
        UserRepository::is_last_administrator_on_tx(&mut conn, user)
            .await
            .map(Value::Bool)
            .map_err(|e| ServiceError::Internal(format!("look for another administrator: {e}")))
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

    /// The final soft delete: the anonymized name and address, with the machine's `deactivate`
    /// verb (its `on_enter` effects apply) for an account that is active, the only state the verb
    /// leaves; any other account cannot sign in already and keeps its status. The password and
    /// `deleted_at` are columns the generic service refuses to change, so they are written beside
    /// it, in the same transaction.
    ///
    /// Answers the id only: the engine stores what a step answers.
    async fn soft_delete_user(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let id_text = id.to_string();
        let users = &self.rt.get()?.workflows.user;
        let found = users.get_by_id(&id_text).await?.ok_or(ServiceError::NotFound)?;
        let mut fields = fields_of(params);
        let saved = if found.status == UserStatus::Active {
            fields.insert("status".to_string(), json!("inactive"));
            let write = Box::pin(users.partial_update(&id_text, fields));
            backbone_core::write_guard::as_transition("deactivate", write).await?
        } else {
            Box::pin(users.partial_update(&id_text, fields)).await?
        };
        saved.ok_or(ServiceError::NotFound)?;
        let tx = step_tx()?;
        let mut conn = tx.conn().await;
        UserRepository::mark_deleted_on_tx(&mut conn, id)
            .await
            .map_err(|e| ServiceError::Internal(format!("mark the account deleted: {e}")))?;
        Ok(json!({ "id": id }))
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
