// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `SecurityEventResponse` (ADR-0035): the triage of an event
//! (what the module's own row says, no external scorer), the response it can
//! perform, the security-team roster from the module's role tables, and the
//! resolution through the machine's own verbs.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, id_of};
use super::*;

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct SecurityEventResponseActionsImpl {
    rt: RuntimeHandle,
}

impl SecurityEventResponseActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

impl SecurityEventResponseActionsImpl {
    /// The event's own row.
    async fn event(&self, id: &str) -> ServiceResult<serde_json::Value> {
        let found = self.rt.get()?
            .security_event
            .get_by_id(id)
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&found).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// The users holding the module's `security` role, as rows.
    async fn security_role_holders(&self) -> ServiceResult<Vec<serde_json::Value>> {
        let rt = self.rt.get()?;
        let mut filters = HashMap::new();
        filters.insert("name".to_string(), "security".to_string());
        let (roles, _) = rt.role.list(1, 10, filters).await?;
        let mut holders = Vec::new();
        for role in roles {
            let value = serde_json::to_value(&role).map_err(|e| ServiceError::Internal(e.to_string()))?;
            let Some(role_id) = value.get("id").and_then(Value::as_str) else { continue };
            let mut grants = HashMap::new();
            grants.insert("role_id".to_string(), role_id.to_string());
            let (rows, _) = rt.user_role.list(1, 100, grants).await?;
            for grant in rows {
                if let Ok(value) = serde_json::to_value(&grant) {
                    holders.push(value);
                }
            }
        }
        Ok(holders)
    }
}

#[async_trait]
impl SecurityEventResponseActions for SecurityEventResponseActionsImpl {
    /// Triage from the event's own row: which severities need a response, and
    /// whether a notification is warranted. No external risk scorer exists, so
    /// the row's severity is the risk score.
    async fn analyze_security_event(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = params.get("event_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let event = self.event(&id).await?;
        let severity = event.get("severity").and_then(Value::as_str).unwrap_or("low").to_string();
        let auto = matches!(severity.as_str(), "high" | "critical");
        let notify = matches!(severity.as_str(), "medium" | "high" | "critical");
        let actions: Vec<&str> = if auto { vec!["lock_account_if_compromised"] } else { vec![] };
        Ok(json!({
            "requires_auto_response": auto,
            "actions": actions,
            "risk_score": match severity.as_str() { "low" => 25, "medium" => 50, "high" => 75, _ => 100 },
            "should_notify": notify,
        }))
    }

    /// The response the module can perform itself: the account of the event's
    /// user is suspended through the machine's verb when the analysis named
    /// the lock; nothing else (IP blocking is the platform edge's, not this
    /// module's).
    async fn execute_security_response(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let event_id = params.get("event_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let actions = params.get("actions").and_then(Value::as_array).cloned().unwrap_or_default();
        let event = self.event(&event_id).await?;
        let user = event.get("user_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let mut executed: Vec<String> = Vec::new();
        let mut locked = false;
        if !user.is_empty() && actions.iter().any(|a| a == "lock_account_if_compromised") {
            let rt = self.rt.get()?;
            let mut fields = HashMap::new();
            fields.insert("status".to_string(), json!("suspended"));
            if backbone_core::write_guard::as_transition("suspend", rt.workflows.user.partial_update(&user, fields))
                .await?
                .is_some()
            {
                locked = true;
                executed.push("lock_account_if_compromised".into());
            }
        }
        Ok(json!({ "executed": executed, "blocked_ip": Value::Null, "account_locked": locked }))
    }

    /// Critical events need a human immediately.
    async fn check_immediate_attention_required(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let severity = params.get("severity").and_then(Value::as_str).unwrap_or("low");
        Ok(json!({ "required": severity == "critical" }))
    }

    /// The escalation the module can perform: notify the security lead
    /// directly (no Ticket entity lives here) with the critical alert.
    async fn escalate_to_lead(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let rt = self.rt.get()?;
        let lead = self.security_role_holders().await?.into_iter().next();
        let lead_id = lead
            .as_ref()
            .and_then(|grant| grant.get("user_id").and_then(Value::as_str))
            .unwrap_or_default()
            .to_string();
        let _ = rt;
        let event_id = params.get("event_id").and_then(Value::as_str).unwrap_or_default().to_string();
        tracing::warn!(target: "backbone::workflow", event_id = %event_id, lead = %lead_id, "a security event was escalated to the module's security lead");
        Ok(json!({ "lead": lead_id, "escalated": true }))
    }

    /// A low-severity event older than the flow's patience with no resolution
    /// is treated as a false positive.
    async fn check_low_risk_false_positive(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let id = params.get("event_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let event = self.event(&id).await?;
        let severity = event.get("severity").and_then(Value::as_str).unwrap_or("low");
        Ok(json!({ "auto_resolve": severity == "low" }))
    }

    /// The machine's `auto_resolve` verb (unresolved -> resolved) through the
    /// generated service.
    async fn auto_resolve_event(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let id = id_of(params)?;
        let service = &self.rt.get()?.security_event;
        let mut fields = HashMap::new();
        fields.insert("resolved".to_string(), Value::Bool(true));
        let moved = backbone_core::write_guard::as_transition("auto_resolve", service.partial_update(&id.to_string(), fields))
            .await?
            .ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&moved).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// `get_security_team_emails()` — the addresses of the module's security
    /// role holders.
    async fn fn_get_security_team_emails(&self, _ctx: &WriteCtx, _args: &[Value]) -> ServiceResult<Value> {
        let rt = self.rt.get()?;
        let mut emails = Vec::new();
        for grant in self.security_role_holders().await? {
            if let Some(user) = grant.get("user_id").and_then(Value::as_str) {
                if let Ok(Some(found)) = rt.workflows.user.get_by_id(user).await {
                    emails.push(found.email);
                }
            }
        }
        Ok(json!(emails))
    }

    /// `get_event_resolved_by(event_id)` — from the event's own row.
    async fn fn_get_event_resolved_by(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let id = args.first().and_then(Value::as_str).unwrap_or_default();
        let event = self.event(id).await?;
        Ok(event.get("resolved_by_user_id").cloned().unwrap_or(Value::Null))
    }

    /// `get_event_resolution_notes(event_id)` — from the event's own row.
    async fn fn_get_event_resolution_notes(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let id = args.first().and_then(Value::as_str).unwrap_or_default();
        let event = self.event(id).await?;
        Ok(event.get("resolution_notes").cloned().unwrap_or(Value::Null))
    }
}
