// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `ImpersonationRequest` (ADR-0035): the validation over the
//! module's own tables, the concurrent-session count, and the expiry through
//! the session machine's own `auto_expire` verb.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, id_of, user_email, user_name, user_of};
use super::*;

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct ImpersonationRequestActionsImpl {
    rt: RuntimeHandle,
}

impl ImpersonationRequestActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

#[async_trait]
impl ImpersonationRequestActions for ImpersonationRequestActionsImpl {
    /// An admin may not impersonate themselves, needs the role, and must say
    /// why (the module's own role tables decide).
    async fn validate_impersonation(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let admin = super::super::user_of(params, "admin_id")?;
        let target = super::super::user_of(params, "target_user_id")?;
        let reason = params.get("reason").and_then(Value::as_str).unwrap_or_default();
        let rt = self.rt.get()?;
        let (can, error) = if admin == target {
            (false, json!("an admin cannot impersonate themselves"))
        } else if !super::super::user_has_role(rt, admin, "admin").await? {
            (false, json!("only an admin may impersonate"))
        } else if reason.trim().is_empty() {
            (false, json!("impersonation requires a reason"))
        } else {
            (true, Value::Null)
        };
        Ok(json!({ "can_proceed": can, "error": error }))
    }

    /// The admin's live impersonation sessions.
    async fn count_active_sessions(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let admin = super::super::user_of(params, "admin_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("admin_id".to_string(), admin.to_string());
        filters.insert("status".to_string(), "active".to_string());
        let (rows, total) = rt.workflows.impersonation_session.list(1, 10, filters).await?;
        Ok(json!({ "count": rows.len() as i64, "total": total }))
    }

    /// The machine's `auto_expire` verb (active -> expired) through the
    /// generated service.
    async fn auto_expire_session(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let service = &self.rt.get()?.workflows.impersonation_session;
        let mut fields = HashMap::new();
        fields.insert("status".to_string(), json!("expired"));
        let moved = backbone_core::write_guard::as_transition("auto_expire", service.partial_update(&id.to_string(), fields))
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&moved).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// `calculate_duration(session_id)` — the minutes the session ran.
    async fn fn_calculate_duration(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let id = args
            .first()
            .and_then(Value::as_str)
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or_else(|| ServiceError::Validation("the function names no session".into()))?;
        let rt = self.rt.get()?;
        let session = rt
            .workflows
            .impersonation_session
            .get_by_id(&id.to_string())
            .await?
            .ok_or(ServiceError::NotFound)?;
        let value = serde_json::to_value(&session).map_err(|e| ServiceError::Internal(e.to_string()))?;
        let started = value
            .get("started_at")
            .and_then(Value::as_str)
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&chrono::Utc))
            .unwrap_or_else(chrono::Utc::now);
        Ok(json!((chrono::Utc::now() - started).num_minutes()))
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

    /// `get_user_name(user)` — the module's own user table.
    async fn fn_get_user_name(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = args
            .first()
            .and_then(Value::as_str)
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or_else(|| ServiceError::Validation("the function names no user id".into()))?;
        let rt = self.rt.get()?;
        Ok(Value::String(user_name(rt, user).await?))
    }
}
