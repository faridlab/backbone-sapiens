// This directory's extension (hand-written; ADR-0031). The generated mod.rs pulls it
// in with include!, so its lines resolve against this directory.

// What the workflow Actions impls share: the module's own services, over the
// one database an engine runs on. Each engine carries its own runtime into its
// definitions (`build_background_tasks_with_runtime`), so an engine built over
// a tenant's pool acts only on that tenant's services; there is no process-wide
// binding a second build could leave pointing at another database.

// `Arc` is already in scope: the generated mod.rs imports it.
use backbone_core::service::{ServiceError, ServiceResult};

/// The wider set of services the bespoke verbs call (the generated
/// `WorkflowServices` holds only what entity actions write through). Every
/// service in it must be built over the same pool as the engine it serves.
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
    /// The account-deletion flow soft-deletes a user's devices; no workflow
    /// writes devices as an entity step, so they are not in `WorkflowServices`.
    pub mfa_device: Arc<crate::application::service::MFADeviceService>,
    pub effective_permission_cache: Arc<crate::application::service::EffectivePermissionCacheService>,
}

/// The runtime one Actions impl acts through. Empty only for an impl built
/// with `Default`, which the generated `build_background_tasks` does: such an
/// impl refuses every bespoke verb instead of guessing which database to act on.
#[derive(Clone, Default)]
pub(crate) struct RuntimeHandle(Option<Arc<WorkflowRuntime>>);

impl RuntimeHandle {
    /// A handle over `runtime`.
    pub(crate) fn new(runtime: Arc<WorkflowRuntime>) -> Self {
        Self(Some(runtime))
    }

    /// The runtime, or a refusal naming how to build an engine that has one.
    pub(crate) fn get(&self) -> ServiceResult<&WorkflowRuntime> {
        self.0.as_deref().ok_or_else(|| {
            ServiceError::Internal(
                "this sapiens workflow engine was built without a runtime: build it with \
                 build_background_tasks_with_runtime (or SapiensModule::builder) so its \
                 bespoke steps act on the engine's own database"
                    .into(),
            )
        })
    }
}

/// The engine over the module's workflows for one database: entity actions
/// write through `runtime.workflows` and the bespoke verbs act through
/// `runtime`, so every step of every instance runs on that database's services.
///
/// `pool` and every service in `runtime` must be built over the same database.
/// The module builder calls this for the pool it is given, so a composing
/// service that runs one engine per database (a boot database and one per
/// tenant) builds the module over each pool and takes its engine:
///
/// ```ignore
/// let tasks = backbone_sapiens::SapiensModule::builder()
///     .with_database(tenant_pool)
///     .build()?
///     .into_background_tasks();
/// ```
///
/// or calls this directly with a runtime it assembled over that pool.
///
/// The generated `build_background_tasks(pool, services)` builds the hand
/// halves with `Default`, so its bespoke steps carry no runtime and refuse;
/// use this function instead.
pub fn build_background_tasks_with_runtime(
    pool: backbone_orm::PgPool,
    runtime: Arc<WorkflowRuntime>,
) -> backbone_core::workflow::BackgroundTasks {
    let services = Arc::new(runtime.workflows.clone_shallow());
    let definitions: Vec<Arc<dyn backbone_core::workflow::WorkflowDefinition>> = vec![
        Arc::new(AccountDeletionWorkflow::new(
            services.clone(),
            Arc::new(AccountDeletionActionsImpl::new(runtime.clone())),
        )),
        Arc::new(UserAnonymizationRequestWorkflow::new(
            services.clone(),
            Arc::new(UserAnonymizationRequestActionsImpl::new(runtime.clone())),
        )),
        Arc::new(DataExportRequestWorkflow::new(
            services.clone(),
            Arc::new(DataExportRequestActionsImpl::new(runtime.clone())),
        )),
        Arc::new(ImpersonationRequestWorkflow::new(
            services.clone(),
            Arc::new(ImpersonationRequestActionsImpl::new(runtime.clone())),
        )),
        Arc::new(PasswordResetWorkflow::new(services.clone(), Arc::new(PasswordResetActionsImpl::default()))),
        Arc::new(SecurityEventResponseWorkflow::new(
            services.clone(),
            Arc::new(SecurityEventResponseActionsImpl::new(runtime.clone())),
        )),
        Arc::new(TemporaryPermissionGrantWorkflow::new(
            services.clone(),
            Arc::new(TemporaryPermissionGrantActionsImpl::new(runtime.clone())),
        )),
        Arc::new(UserSuspensionWorkflow::new(services, Arc::new(UserSuspensionActionsImpl::new(runtime)))),
    ];
    backbone_core::workflow::BackgroundTasks::new(Arc::new(backbone_core::workflow::WorkflowEngine::new(
        pool,
        WORKFLOW_SCHEMA,
        definitions,
    )))
}

/// The `id` parameter of a step, as a uuid.
pub fn id_of(params: &serde_json::Value) -> ServiceResult<uuid::Uuid> {
    params
        .get("id")
        .and_then(|v| v.as_str())
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or_else(|| ServiceError::Validation("the step names no record id".into()))
}

/// The transaction the engine opened for the step.
pub(crate) fn step_tx() -> ServiceResult<std::sync::Arc<backbone_orm::WriteTx>> {
    backbone_orm::current_write_tx()
        .ok_or_else(|| ServiceError::Internal("no write transaction is active for the step".into()))
}

/// The argument `at` of a workflow function, as a uuid; `None` when it is missing or no uuid.
pub(crate) fn uuid_arg(args: &[serde_json::Value], at: usize) -> Option<uuid::Uuid> {
    args.get(at).and_then(serde_json::Value::as_str).and_then(|s| uuid::Uuid::parse_str(s).ok())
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
/// module's own role tables. Every check for `admin` means an administrator, so
/// it is also true for `SUPER_ADMIN`.
///
/// # Errors
/// A database error: a role that cannot be read is not a "no", as one caller refuses on a "yes".
pub async fn user_has_role(runtime: &WorkflowRuntime, user: uuid::Uuid, role: &str) -> ServiceResult<bool> {
    use crate::infrastructure::persistence::UserRepository;
    let wanted = role.to_uppercase();
    let names = if wanted == "ADMIN" { UserRepository::ADMINISTRATOR_ROLES.to_vec() } else { vec![wanted.as_str()] };
    UserRepository::holds_a_role(runtime.profile_repository.pool(), user, &names)
        .await
        .map_err(|e| ServiceError::Internal(format!("read the roles of the user: {e}")))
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
            temporary_permission: self.temporary_permission.clone(),
            user: self.user.clone(),
        }
    }
}
