// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `DataExportRequest` (ADR-0035): the authorization check
//! over the module's own role tables, the collection of the user's rows, the
//! export file, and the record's state moves through its machine's verbs.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, fields_of, id_of, user_email, user_has_role};
use super::*;

fn arg_uuid(args: &[Value], i: usize) -> ServiceResult<uuid::Uuid> {
    args.get(i)
        .and_then(Value::as_str)
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or_else(|| ServiceError::Validation("the function names no user id".into()))
}

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct DataExportRequestActionsImpl {
    rt: RuntimeHandle,
}

impl DataExportRequestActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

impl DataExportRequestActionsImpl {
    /// Run a DataExport verb as a transition through the generated service.
    async fn export_transition(&self, id: &str, verb: &str, status: &str, params: &Value) -> ServiceResult<Value> {
        let service = &self.rt.get()?.workflows.data_export;
        let mut fields = fields_of(params);
        fields.insert("status".to_string(), Value::String(status.to_string()));
        let moved = backbone_core::write_guard::as_transition(verb, service.partial_update(id, fields))
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&moved).map_err(|e| ServiceError::Internal(e.to_string()))
    }
}

#[async_trait]
impl DataExportRequestActions for DataExportRequestActionsImpl {
    /// A user reads their own data; anyone else needs the admin role and a
    /// justification (the module's own role tables decide).
    async fn validate_export_request(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let requester = super::super::user_of(params, "requester_id")?;
        let user = super::super::user_of(params, "user_id")?;
        let justification = params.get("justification").and_then(Value::as_str).unwrap_or_default();
        let rt = self.rt.get()?;
        let (authorized, error) = if requester == user {
            (true, Value::Null)
        } else if user_has_role(rt, requester, "admin").await? {
            if justification.trim().is_empty() {
                (false, json!("an export of another user's data needs a justification"))
            } else {
                (true, Value::Null)
            }
        } else {
            (false, json!("only the user or an admin with a justification may export this data"))
        };
        Ok(json!({ "authorized": authorized, "error": error }))
    }

    /// Collect the user's rows from this module's tables.
    async fn collect_user_data(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = super::super::user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (settings, _) = rt.user_settings.list(1, 10, filters.clone()).await?;
        let profile = rt.profile_repository.find_by_user(user).await
            .map_err(|e| ServiceError::Repository(backbone_core::RepositoryError::DatabaseError(e.to_string())))?;
        let (roles, _) = rt.user_role.list(1, 100, filters.clone()).await?;
        let (permissions, _) = rt.user_permission.list(1, 100, filters).await?;
        let data = json!({ "settings": settings, "profile": profile, "roles": roles, "permissions": permissions });
        Ok(json!({ "data": data, "count": 4 }))
    }

    /// Render the export as the requested format (JSON inline; the composing
    /// service's storage owns any real file).
    async fn generate_data_export(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let data = params.get("data").cloned().unwrap_or(Value::Null);
        let format = params.get("format").and_then(Value::as_str).unwrap_or("json");
        if !format.eq_ignore_ascii_case("json") {
            return Err(ServiceError::Validation(format!(
                "this module renders JSON exports only, not `{format}`"
            )));
        }
        let size = serde_json::to_string(&data).map(|text| text.len()).unwrap_or_default();
        Ok(json!({
            "file_url": Value::Null,
            "size": size,
            "note": "the export is returned inline; a composing service stores it and rewrites file_url",
        }))
    }

    /// The machine's `start_processing` verb (pending -> processing).
    async fn start_processing(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        self.export_transition(&id.to_string(), "start_processing", "processing", params).await
    }

    /// The machine's `complete` verb (processing -> completed), carrying the
    /// file facts and the expiry.
    async fn complete_export(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let mut params = params.clone();
        if let Some(map) = params.as_object_mut() {
            map.insert("completed_at".into(), json!(chrono::Utc::now().to_rfc3339()));
        }
        self.export_transition(&id.to_string(), "complete", "completed", &params).await
    }

    /// The machine's `fail` verb, carrying the error.
    async fn fail_export(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let mut params = params.clone();
        if let Some(map) = params.as_object_mut() {
            map.insert("completed_at".into(), json!(chrono::Utc::now().to_rfc3339()));
        }
        self.export_transition(&id.to_string(), "fail", "failed", &params).await
    }

    /// The workflow's expiry arithmetic: `now() + INTERVAL 'N unit'`,
    /// evaluated on the module's clock.
    async fn calculate(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let expression = params.get("expression").and_then(Value::as_str).unwrap_or_default();
        let mut at = chrono::Utc::now();
        let mut read = expression;
        while let Some(start) = read.find('\'') {
            let Some(end_len) = read[start + 1..].find('\'') else { break };
            let interval = &read[start + 1..start + 1 + end_len];
            let mut parts = interval.split_whitespace();
            if let (Some(n), Some(unit)) = (parts.next(), parts.next()) {
                let n: i64 = n.parse().unwrap_or(0);
                at += match unit {
                    "day" | "days" => chrono::Duration::days(n),
                    "hour" | "hours" => chrono::Duration::hours(n),
                    "minute" | "minutes" => chrono::Duration::minutes(n),
                    "week" | "weeks" => chrono::Duration::weeks(n),
                    _ => chrono::Duration::zero(),
                };
            }
            read = &read[start + 1 + end_len + 1..];
        }
        Ok(Value::String(at.to_rfc3339()))
    }

    /// `has_role(user, role)` — the module's own role tables.
    async fn fn_has_role(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = arg_uuid(args, 0)?;
        let role = args.get(1).and_then(Value::as_str).unwrap_or_default();
        let rt = self.rt.get()?;
        Ok(Value::Bool(user_has_role(rt, user, role).await?))
    }

    /// `get_user_email(user)` — the module's own user table.
    async fn fn_get_user_email(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = arg_uuid(args, 0)?;
        let rt = self.rt.get()?;
        Ok(Value::String(user_email(rt, user).await?))
    }

    /// `format_file_size(bytes)` — a human-readable size for a notification.
    async fn fn_format_file_size(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let bytes = args.first().and_then(Value::as_f64).unwrap_or_default();
        const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
        let mut size = bytes;
        let mut unit = 0;
        while size >= 1024.0 && unit < UNITS.len() - 1 {
            size /= 1024.0;
            unit += 1;
        }
        Ok(Value::String(if unit == 0 {
            format!("{bytes:.0} B")
        } else {
            format!("{size:.1} {}", UNITS[unit])
        }))
    }
}
