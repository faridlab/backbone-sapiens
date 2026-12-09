// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `TemporaryPermissionGrant` (ADR-0035): the duration and
//! duplicate checks, the activation and expiry through the record machine's
//! own verbs, and the permission-cache invalidation.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, id_of, user_email, user_of};
use super::*;

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct TemporaryPermissionGrantActionsImpl {
    rt: RuntimeHandle,
}

impl TemporaryPermissionGrantActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

#[async_trait]
impl TemporaryPermissionGrantActions for TemporaryPermissionGrantActionsImpl {
    /// A grant may last at most 30 days and must lie in the future.
    async fn validate_temp_permission_duration(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let max_days = params.get("max_days").and_then(Value::as_i64).unwrap_or(30);
        let expires_at = params
            .get("expires_at")
            .and_then(Value::as_str)
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&chrono::Utc))
            .ok_or_else(|| ServiceError::Validation("expires_at is not a timestamp".into()))?;
        let now = chrono::Utc::now();
        let (valid, error, days) = if expires_at <= now {
            (false, json!("the expiry lies in the past"), 0i64)
        } else if (expires_at - now).num_days() > max_days {
            (false, json!(format!("a temporary permission may last at most {max_days} days")), (expires_at - now).num_days())
        } else {
            (true, Value::Null, (expires_at - now).num_days())
        };
        Ok(json!({ "valid": valid, "error": error, "duration_days": days }))
    }

    /// Whether an active grant of the same permission already exists.
    async fn check_duplicate_permission(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let permission = super::super::user_of(params, "permission_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        filters.insert("permission_id".to_string(), permission.to_string());
        filters.insert("status".to_string(), "active".to_string());
        let (rows, _) = rt.workflows.temporary_permission.list(1, 10, filters).await?;
        Ok(json!({ "exists": !rows.is_empty() }))
    }

    /// Find the user's pending grant of the permission and run the machine's
    /// `activate` verb on it.
    async fn activate_permission(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let permission = super::super::user_of(params, "permission_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        filters.insert("permission_id".to_string(), permission.to_string());
        filters.insert("status".to_string(), "pending".to_string());
        let (rows, _) = rt.workflows.temporary_permission.list(1, 10, filters).await?;
        let grant = rows
            .into_iter()
            .next()
            .ok_or(ServiceError::NotFound)?;
        let id = serde_json::to_value(&grant)
            .map_err(|err| ServiceError::Internal(format!("the grant row does not serialise: {err}")))?
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| ServiceError::Internal("the grant row names no id".into()))?;
        let mut fields = HashMap::new();
        fields.insert("status".to_string(), json!("active"));
        let moved =
            backbone_core::write_guard::as_transition("activate", rt.workflows.temporary_permission.partial_update(&id, fields))
                .await?
                .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&moved).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// Drop the user's rows of the effective-permission cache (soft-deleted;
    /// the next permission read rebuilds them).
    async fn invalidate_permission_cache(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (rows, _) = rt.effective_permission_cache.list(1, 1000, filters).await?;
        let mut cleared = 0u64;
        for row in rows {
            let value = serde_json::to_value(&row).map_err(|e| ServiceError::Internal(e.to_string()))?;
            if let Some(id) = value.get("id").and_then(Value::as_str) {
                if rt.effective_permission_cache.soft_delete(id).await? {
                    cleared += 1;
                }
            }
        }
        Ok(json!({ "cleared": cleared }))
    }

    /// The machine's `auto_expire` verb on the grant.
    async fn auto_expire_permission(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let service = &self.rt.get()?.workflows.temporary_permission;
        let mut fields = HashMap::new();
        fields.insert("status".to_string(), json!("expired"));
        let moved = backbone_core::write_guard::as_transition("auto_expire", service.partial_update(&id.to_string(), fields))
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&moved).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// `calculate_duration(from, to)` — the minutes between two timestamps.
    async fn fn_calculate_duration(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let parse = |value: &Value| -> ServiceResult<chrono::DateTime<chrono::Utc>> {
            let text = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            chrono::DateTime::parse_from_rfc3339(&text)
                .map(|t| t.with_timezone(&chrono::Utc))
                .map_err(|_| ServiceError::Validation("the function names no timestamp".into()))
        };
        let from = args.first().map(parse).transpose()?.unwrap_or_else(chrono::Utc::now);
        let to = args.get(1).map(parse).transpose()?.unwrap_or_else(chrono::Utc::now);
        Ok(json!((to - from).num_minutes().max(0)))
    }

    /// `get_permission_name(permission)` — the permission's own row.
    async fn fn_get_permission_name(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let id = args
            .first()
            .and_then(Value::as_str)
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or_else(|| ServiceError::Validation("the function names no permission".into()))?;
        let permission = self.rt.get()?.permission.get_by_id(&id.to_string()).await?.ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&permission)
            .map(|v| v.get("name").cloned().unwrap_or(Value::Null))
            .map_err(|e| ServiceError::Internal(e.to_string()))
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
