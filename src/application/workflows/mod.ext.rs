// This directory's extension (hand-written; ADR-0031). The generated mod.rs pulls it
// in with include!, so its lines resolve against this directory.

// What the workflow Actions impls share: the module's own services, bound
// once by the module's build (the impls themselves are built with `Default`
// and hold nothing). Held weakly, exactly as the triggers' bindings are: the
// module owns the strong handles.

// `Arc` is already in scope: the generated mod.rs imports it.
use std::sync::OnceLock;

use backbone_core::service::{ServiceError, ServiceResult};

/// The wider set of services the bespoke verbs call (the generated
/// `WorkflowServices` holds only what entity actions write through).
pub struct WorkflowRuntime {
    pub workflows: WorkflowServices,
    pub user_settings: Arc<crate::application::service::UserSettingsService>,
    pub profile: Arc<crate::application::service::ProfileService>,
    /// The profiles table is keyed by user_id (no id column), so the generic
    /// cursor list cannot read it; its by-user paths live on the repository.
    pub profile_repository: Arc<crate::infrastructure::persistence::ProfileRepository>,
    pub session: Arc<crate::application::service::SessionService>,
    pub password_reset_token: Arc<crate::application::service::PasswordResetTokenService>,
    pub user_permission: Arc<crate::application::service::UserPermissionService>,
    pub user_role: Arc<crate::application::service::UserRoleService>,
    pub role: Arc<crate::application::service::RoleService>,
    pub permission: Arc<crate::application::service::PermissionService>,
    pub security_event: Arc<crate::application::service::SecurityEventService>,
    pub mfa_backup_code: Arc<crate::application::service::MFABackupCodeService>,
    pub effective_permission_cache: Arc<crate::application::service::EffectivePermissionCacheService>,
}

static RUNTIME: OnceLock<Arc<WorkflowRuntime>> = OnceLock::new();

/// Bind the runtime the Actions impls call; the module's build does this once.
/// Held strongly: the module's own build keeps the only other handle, and a
/// dropped bind would silently starve every later step (a test that lets its
/// Arc go must not take the binding with it).
pub fn bind_workflow_runtime(runtime: Arc<WorkflowRuntime>) {
    let _ = RUNTIME.set(runtime);
}

/// The bound runtime, or a refusal naming what is missing.
pub fn runtime() -> ServiceResult<Arc<WorkflowRuntime>> {
    RUNTIME
        .get()
        .cloned()
        .ok_or_else(|| ServiceError::Internal("the sapiens workflow runtime was never bound".into()))
}

/// The `id` parameter of a step, as a uuid.
pub fn id_of(params: &serde_json::Value) -> ServiceResult<uuid::Uuid> {
    params
        .get("id")
        .and_then(|v| v.as_str())
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or_else(|| ServiceError::Validation("the step names no record id".into()))
}

/// The `user_id` parameter of a step, as a uuid.
pub fn user_of(params: &serde_json::Value, key: &str) -> ServiceResult<uuid::Uuid> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or_else(|| ServiceError::Validation(format!("the step names no {key}")))
}

/// A step's parameters, minus `id`, as the fields to write.
pub fn fields_of(params: &serde_json::Value) -> std::collections::HashMap<String, serde_json::Value> {
    params
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.as_str() != "id")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Whether `user` holds a role named `role` (case-insensitive), from the
/// module's own role tables.
pub async fn user_has_role(runtime: &WorkflowRuntime, user: uuid::Uuid, role: &str) -> ServiceResult<bool> {
    let mut filters = std::collections::HashMap::new();
    filters.insert("user_id".to_string(), user.to_string());
    let (grants, _) = runtime.user_role.list(1, 100, filters).await?;
    for grant in &grants {
        let value = serde_json::to_value(grant).map_err(|e| ServiceError::Internal(e.to_string()))?;
        if let Some(role_id) = value.get("role_id").and_then(|v| v.as_str()) {
            if let Ok(Some(held)) = runtime.role.get_by_id(role_id).await {
                if held.name.eq_ignore_ascii_case(role) {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// The e-mail address of a user of this module.
pub async fn user_email(runtime: &WorkflowRuntime, user: uuid::Uuid) -> ServiceResult<String> {
    runtime
        .workflows
        .user
        .get_by_id(&user.to_string())
        .await?
        .map(|found| found.email)
        .ok_or(ServiceError::NotFound)
}

/// The display name of a user of this module (the username is what the module
/// names its users by).
pub async fn user_name(runtime: &WorkflowRuntime, user: uuid::Uuid) -> ServiceResult<String> {
    runtime
        .workflows
        .user
        .get_by_id(&user.to_string())
        .await?
        .map(|found| found.username)
        .ok_or(ServiceError::NotFound)
}

impl WorkflowServices {
    /// A second handle over the same services (the struct is a plain bag of
    /// `Arc`s; the module builds one for the engine and one for the runtime).
    pub fn clone_shallow(&self) -> WorkflowServices {
        WorkflowServices {
            anonymization_record: self.anonymization_record.clone(),
            data_export: self.data_export.clone(),
            impersonation_session: self.impersonation_session.clone(),
            mfa_device: self.mfa_device.clone(),
            temporary_permission: self.temporary_permission.clone(),
            user: self.user.clone(),
        }
    }
}
