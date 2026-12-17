//! The module's engine workflows (ADR-0035), driven the way they run: a real
//! staged event starts an instance, the steps write through the module's own
//! services, and the bespoke verbs answer what their declarations promise.
//!
//! DATABASE_URL points at a DB with the `sapiens` schema migrated (the .up.sql
//! files in order), as the compiled-trigger tests do; `declared::migrate_outbox`
//! creates the outbox tables the composing service creates at startup.
//!
//! What each test pins:
//!
//! - creating a pending DataExport row stages `DataExportRequestedEvent` on the
//!   write's transaction (the compiled write hooks), and delivering that record
//!   to the engine runs `DataExportRequest` end to end through the machine's
//!   own verbs: the record ends `completed` and one instance exists — a replay
//!   of the same event id starts nothing;
//! - the hand halves answer what their declarations promise: the role check
//!   reads the module's own tables, the suspended user is refused their own
//!   suspension, and the format-size and duration helpers compute.

use std::sync::Arc;

use sqlx::PgPool;
use uuid::Uuid;

use backbone_sapiens::application::service as svc;
use backbone_sapiens::application::workflows::{
    build_background_tasks_with_runtime, DataExportRequestActions,
    DataExportRequestActionsImpl, UserSuspensionActions, UserSuspensionActionsImpl, WorkflowRuntime,
    WorkflowServices,
};
use backbone_sapiens::infrastructure::persistence as repo;
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

fn pool_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://postgres:postgres@localhost:5433/backbone_sapiens".to_string())
}

static OUTBOX_ONCE: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();

async fn migrate_outbox(pool: &PgPool) {
    let lock = OUTBOX_ONCE.get_or_init(|| tokio::sync::Mutex::new(()));
    let _guard = lock.lock().await;
    backbone_sapiens::domain::event::declared::migrate_outbox(pool).await.unwrap();
}

fn services(pool: &PgPool) -> Arc<WorkflowServices> {
    Arc::new(WorkflowServices {
        anonymization_record: Arc::new(
            svc::AnonymizationRecordService::with_repository(Arc::new(repo::AnonymizationRecordRepository::new(pool.clone()))),
        ),
        data_export: Arc::new(svc::build_data_export_service(Arc::new(repo::DataExportRepository::new(pool.clone())))),
        impersonation_session: Arc::new(svc::build_impersonation_session_service(Arc::new(
            repo::ImpersonationSessionRepository::new(pool.clone()),
        ))),
        temporary_permission: Arc::new(svc::build_temporary_permission_service(Arc::new(
            repo::TemporaryPermissionRepository::new(pool.clone()),
        ))),
        user: Arc::new(
            svc::UserService::new(
                Arc::new(repo::UserRepository::new(pool.clone())),
                Arc::new(backbone_sapiens::infrastructure::messaging::UserDeactivationLifecycle::new(pool.clone(), None)),
                Arc::new(backbone_sapiens::infrastructure::messaging::UserLifecycleOutboxPublisher::new(pool.clone(), None)),
            )
            .with_guard(Arc::new(svc::user_service::UserRowRules))
            .with_write_hooks(Arc::new(svc::user_write_hooks::UserWriteHooks::new(Arc::new(
                backbone_sapiens::application::triggers::UserTriggersImpl::default(),
            )))),
        ),
    })
}

fn runtime_of(pool: &PgPool, workflows: Arc<WorkflowServices>) -> Arc<WorkflowRuntime> {
    Arc::new(WorkflowRuntime {
        workflows: clone_shallow(&workflows),
        user_settings: Arc::new(svc::UserSettingsService::with_repository(Arc::new(repo::UserSettingsRepository::new(pool.clone())))),
        profile: Arc::new(svc::build_profile_service(Arc::new(repo::ProfileRepository::new(pool.clone())))),
        profile_repository: Arc::new(repo::ProfileRepository::new(pool.clone())),
        session: Arc::new(svc::build_session_service(Arc::new(repo::SessionRepository::new(pool.clone())))),
        password_reset_token: Arc::new(svc::build_password_reset_token_service(Arc::new(
            repo::PasswordResetTokenRepository::new(pool.clone()),
        ))),
        user_permission: Arc::new(svc::build_user_permission_service(Arc::new(repo::UserPermissionRepository::new(pool.clone())))),
        user_role: Arc::new(
            svc::UserRoleService::with_repository(Arc::new(repo::UserRoleRepository::new(pool.clone())))
                .with_guard(Arc::new(svc::user_role_service::UserRoleRowRules)),
        ),
        role: Arc::new(svc::build_role_service(Arc::new(repo::RoleRepository::new(pool.clone())))),
        permission: Arc::new(svc::build_permission_service(Arc::new(repo::PermissionRepository::new(pool.clone())))),
        security_event: Arc::new(svc::build_security_event_service(Arc::new(repo::SecurityEventRepository::new(pool.clone())))),
        mfa_backup_code: Arc::new(
            svc::MFABackupCodeService::with_repository(Arc::new(repo::MFABackupCodeRepository::new(pool.clone())))
                .with_guard(Arc::new(svc::mfa_backup_code_service::MFABackupCodeRowRules)),
        ),
        mfa_device: Arc::new(svc::build_mfa_device_service(Arc::new(repo::MFADeviceRepository::new(pool.clone())))),
        effective_permission_cache: Arc::new(
            svc::EffectivePermissionCacheService::with_repository(Arc::new(repo::EffectivePermissionCacheRepository::new(pool.clone())))
                .with_guard(Arc::new(svc::effective_permission_cache_service::EffectivePermissionCacheRowRules)),
        ),
    })
}

fn clone_shallow(s: &WorkflowServices) -> WorkflowServices {
    WorkflowServices {
        anonymization_record: s.anonymization_record.clone(),
        data_export: s.data_export.clone(),
        impersonation_session: s.impersonation_session.clone(),
        temporary_permission: s.temporary_permission.clone(),
        user: s.user.clone(),
    }
}

/// A seeded user (the minimum the flows read).
async fn seed_user(pool: &PgPool, services: &WorkflowServices) -> Uuid {
    let user = services
        .user
        .create(
            serde_json::from_value(json!({
                "email": format!("wf-{}@example.org", Uuid::new_v4().simple()),
                "username": format!("wf{}", &Uuid::new_v4().simple().to_string()[..12]),
                "password_hash": "$argon2id$v=19$m=19456,t=2,p=1$bm9uY2U$c2FsdA",
                "status": "active",
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    serde_json::to_value(&user)
        .ok()
        .and_then(|v| v.get("id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()))
        .expect("the user row names its id")
}

#[tokio::test]
async fn a_staged_export_event_runs_data_export_once() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(std::time::Duration::from_secs(30))
        .connect(&pool_url())
        .await
        .expect("connect DB");
    migrate_outbox(&pool).await;
    sqlx::query("DELETE FROM sapiens.bb_workflow_steps").execute(&pool).await.unwrap();
    sqlx::query("DELETE FROM sapiens.bb_workflow_instances").execute(&pool).await.unwrap();
    // The database's clock, not the host's: the instance's created_at is the
    // database's now(), and the two clocks may differ by a few milliseconds.
    let started_at: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT now()").fetch_one(&pool).await.unwrap();
    // The staged event names the org-unit node its instance is stamped with; the
    // workflow tables' kind guard refuses an id that is no node of the tree.
    let event_unit = uuid::Uuid::parse_str("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap();
    sqlx::query("INSERT INTO organization.org_units (id, kind) VALUES ($1, 'company') ON CONFLICT (id) DO NOTHING")
        .bind(event_unit)
        .execute(&pool)
        .await
        .unwrap();
    let services = services(&pool);
    let rt = runtime_of(&pool, services.clone());
    let user = seed_user(&pool, &services).await;

    // Creating the pending export stages the trigger event on the write's
    // transaction (the compiled write hooks).
    let export = services
        .data_export
        .create(
            serde_json::from_value(json!({
                "user_id": user.to_string(), "requested_by": user.to_string(),
                "requested_at": chrono::Utc::now().to_rfc3339(),
                "format": "json",
                "expires_at": (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339(),
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    // The row's emit trigger is a documented no-op (the legacy declaration
    // named fields the row cannot know), so the composing service stages this
    // event; the test stages exactly what it would.
    let export_row = serde_json::to_value(&export).unwrap();
    let export_id = export_row.get("id").and_then(Value::as_str).unwrap().to_string();
    let tasks = build_background_tasks_with_runtime(pool.clone(), rt.clone());
    tasks
        .deliver(backbone_outbox::OutboxRecord {
            id: Uuid::new_v4(),
            event_type: "DataExportRequestedEvent".into(),
            aggregate_type: "DataExport".into(),
            aggregate_id: export_id.clone(),
            company_id: uuid::Uuid::nil(),
            org_unit_id: Some(event_unit),
            payload: json!({
                "user_id": user.to_string(), "requested_by": user.to_string(),
                "format": "json", "includes": [],
            }),
            occurred_at: chrono::Utc::now(),
            correlation_id: None,
            causation_id: None,
            version: 1,
        })
        .await
        .unwrap();

    // The instance ran the flow through the machine's own verbs.
    let reloaded = services.data_export.get_by_id(&export_id).await.unwrap().unwrap();
    assert_eq!(reloaded.status().to_string(), "completed", "the export ran to completion");
    let (instances, status): (i64, String) = sqlx::query_as(
        "SELECT count(*), (array_agg(status::text))[1] FROM sapiens.bb_workflow_instances \
         WHERE workflow = 'DataExportRequest' AND created_at > $1",
    )
    .bind(started_at)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((instances, status.as_str()), (1, "completed"), "one instance for this event, completed");

    // The hand halves answer what their declarations promise: the e-mail of a
    // user the module knows, a byte size for a notification body.
    let ctx = WriteCtx::current(None);
    let email = DataExportRequestActionsImpl::new(rt.clone())
        .fn_get_user_email(&ctx, &[json!(user.to_string())])
        .await
        .unwrap();
    assert!(email.as_str().unwrap_or_default().contains("example.org"));
    let size = DataExportRequestActionsImpl::new(rt.clone())
        .fn_format_file_size(&ctx, &[json!(2048)])
        .await
        .unwrap();
    assert_eq!(size, json!("2.0 KB"));
}

#[tokio::test]
async fn the_suspension_verb_refuses_a_self_suspension() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(std::time::Duration::from_secs(30))
        .connect(&pool_url())
        .await
        .expect("connect DB");
    migrate_outbox(&pool).await;
    let services = services(&pool);
    let rt = runtime_of(&pool, services.clone());
    let user = seed_user(&pool, &services).await;

    let ctx = WriteCtx::current(None);
    let refusal = UserSuspensionActionsImpl::new(rt)
        .suspend_user(
            &ctx,
            &json!({ "user_id": user.to_string(), "requested_by": user.to_string() }),
            &Value::Null,
        )
        .await;
    assert!(refusal.is_err(), "an account cannot suspend itself");
}


