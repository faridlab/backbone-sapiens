// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `UserSuspension` (ADR-0035): the User machine's verbs are
//! hand-written, so the state moves run through the generated user service as
//! transitions — the machine's checks, its `on_enter` effects (session
//! revocation, the suspension e-mail, the admin notification) all apply.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, user_has_role, user_of};
use super::*;

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct UserSuspensionActionsImpl {
    rt: RuntimeHandle,
}

impl UserSuspensionActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

impl UserSuspensionActionsImpl {
    /// Run a User verb as a transition through the generated service. Answers the id and the
    /// status only: the engine stores what a step answers, and the row has the password hash.
    async fn user_transition(
        &self,
        id: &str,
        verb: &str,
        status: &str,
    ) -> ServiceResult<Value> {
        let service = &self.rt.get()?.workflows.user;
        let mut fields = HashMap::new();
        fields.insert("status".to_string(), Value::String(status.to_string()));
        backbone_core::write_guard::as_transition(verb, service.partial_update(id, fields))
            .await?
            .ok_or(ServiceError::NotFound)?;
        Ok(json!({ "id": id, "status": status }))
    }
}

#[async_trait]
impl UserSuspensionActions for UserSuspensionActionsImpl {
    /// The machine's `suspend` verb, with the machine's own "not your own
    /// account" rule enforced against the event's requester (a workflow step
    /// carries no request actor).
    async fn suspend_user(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let requested_by = user_of(params, "requested_by")?;
        if user == requested_by {
            return Err(ServiceError::Validation("an account cannot suspend itself".into()));
        }
        self.user_transition(&user.to_string(), "suspend", "suspended").await
    }

    /// The machine's `unsuspend` verb (suspended -> active).
    async fn unsuspend_user(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        self.user_transition(&user.to_string(), "unsuspend", "active").await
    }

    /// `has_role(user, role)`: the module's own role tables.
    async fn fn_has_role(&self, _ctx: &WriteCtx, args: &[Value]) -> ServiceResult<Value> {
        let user = args
            .first()
            .and_then(Value::as_str)
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or_else(|| ServiceError::Validation("the function names no user id".into()))?;
        let role = args.get(1).and_then(Value::as_str).unwrap_or_default();
        Ok(Value::Bool(user_has_role(self.rt.get()?, user, role).await?))
    }
}
