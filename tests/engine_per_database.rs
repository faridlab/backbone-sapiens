//! One workflow engine per database: what a composing service that runs an
//! engine for its boot database and one for each tenant database relies on.
//!
//! Every test gets its own migrated databases from `backbone-testing`
//! (`DATABASE_URL` names the server; the harness clones a template built from
//! the organization stub and the module's migrations), so nothing here depends
//! on rows another test or a previous run left.
//!
//! What each test pins:
//!
//! - two modules built over two databases each run their engine on their own
//!   database: a data export delivered to the second engine completes there,
//!   its bespoke collection step reads that database's profile, and the first
//!   database runs nothing;
//! - the profile repository's by-user paths ride the caller's write
//!   transaction: a read sees the transaction's own row, and a delete is undone
//!   with the transaction;
//! - creating a password-reset token stages `PasswordResetRequestedEvent` with
//!   the user's e-mail, and that staged event runs the engine's PasswordReset
//!   workflow past `find_user` to a freshly generated token.

use backbone_orm::org_scope::{with_org_request_scope, OrgScope};
use backbone_outbox::OutboxRecord;
use backbone_sapiens::infrastructure::persistence::ProfileRepository;
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// A fresh database with the outbox tables the composing service creates at startup and one
/// company node the engine's instances can be stamped with.
async fn database() -> Result<(TestDatabase, Uuid), Box<dyn std::error::Error + Send + Sync>> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let unit = Uuid::new_v4();
    sqlx::query("INSERT INTO organization.org_units (id, kind) VALUES ($1, 'company')")
        .bind(unit)
        .execute(db.pool())
        .await?;
    Ok((db, unit))
}

/// An active user created through the module's own service; answers its id and e-mail.
async fn seed_user(
    module: &SapiensModule,
    pool: &PgPool,
) -> Result<(Uuid, String), Box<dyn std::error::Error + Send + Sync>> {
    let email = format!("wf-{}@example.org", Uuid::new_v4().simple());
    let created = module
        .user_service
        .create(serde_json::from_value(json!({
            "email": email,
            "username": format!("wf{}", &Uuid::new_v4().simple().to_string()[..12]),
            "password_hash": "$argon2id$v=19$m=19456,t=2,p=1$bm9uY2U$c2FsdA",
            "status": "active",
        }))?)
        .await?;
    let id = serde_json::to_value(&created)?
        .get("id")
        .and_then(Value::as_str)
        .map(Uuid::parse_str)
        .ok_or("the user row names no id")??;
    // A created user starts pending verification; the flows act on verified ones.
    sqlx::query("UPDATE users SET status = 'active' WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok((id, email))
}

async fn seed_profile(pool: &PgPool, user: Uuid, first_name: &str) -> TestResult {
    sqlx::query("INSERT INTO sapiens.profiles (user_id, first_name) VALUES ($1, $2)")
        .bind(user)
        .bind(first_name)
        .execute(pool)
        .await?;
    Ok(())
}

async fn profile_count(pool: &PgPool, user: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM sapiens.profiles WHERE user_id = $1")
        .bind(user)
        .fetch_one(pool)
        .await
}

/// An outbox record as the relay hands it to the engine.
fn record(event_type: &str, aggregate_id: &str, unit: Uuid, payload: Value) -> OutboxRecord {
    OutboxRecord {
        id: Uuid::new_v4(),
        event_type: event_type.into(),
        aggregate_type: "User".into(),
        aggregate_id: aggregate_id.into(),
        company_id: Uuid::nil(),
        org_unit_id: Some(unit),
        payload,
        occurred_at: chrono::Utc::now(),
        correlation_id: None,
        causation_id: None,
        version: 1,
    }
}

#[tokio::test]
async fn each_engine_acts_on_its_own_database() -> TestResult {
    let (boot, _) = database().await?;
    let (tenant, tenant_unit) = database().await?;
    // The boot module is built first, as a composing service builds it at startup, then the
    // tenant's module over the tenant's pool.
    let boot_module = SapiensModule::builder()
        .with_database(boot.pool().clone())
        .build()?;
    let tenant_module = SapiensModule::builder()
        .with_database(tenant.pool().clone())
        .build()?;

    let (boot_user, _) = seed_user(&boot_module, boot.pool()).await?;
    seed_profile(boot.pool(), boot_user, "Boot").await?;
    let (tenant_user, _) = seed_user(&tenant_module, tenant.pool()).await?;
    seed_profile(tenant.pool(), tenant_user, "Tenant").await?;

    // A pending export in the tenant database, delivered to the tenant's engine.
    let export = tenant_module
        .data_export_service
        .create(serde_json::from_value(json!({
            "user_id": tenant_user.to_string(),
            "requested_by": tenant_user.to_string(),
            "requested_at": chrono::Utc::now().to_rfc3339(),
            "format": "json",
            "expires_at": (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339(),
        }))?)
        .await?;
    let export_id = serde_json::to_value(&export)?
        .get("id")
        .and_then(Value::as_str)
        .ok_or("the export row names no id")?
        .to_string();
    tenant_module
        .background_tasks()
        .deliver(record(
            "DataExportRequestedEvent",
            &export_id,
            tenant_unit,
            json!({
                "user_id": tenant_user.to_string(),
                "requested_by": tenant_user.to_string(),
                "format": "json",
                "includes": [],
            }),
        ))
        .await?;

    // The run completed in the tenant database, and its bespoke collection step read the
    // tenant's own profile.
    let (status, step, last_error, context): (String, Option<String>, Option<String>, Value) =
        sqlx::query_as(
            "SELECT status, current_step, last_error, context FROM sapiens.bb_workflow_instances \
         WHERE workflow = 'DataExportRequest'",
        )
        .fetch_one(tenant.pool())
        .await?;
    assert_eq!(
        status, "completed",
        "the tenant's export ran to its end: {step:?} {last_error:?}"
    );
    let collected = context
        .get("user_data")
        .map(Value::to_string)
        .unwrap_or_default();
    assert!(
        collected.contains("Tenant"),
        "the export holds the tenant's profile: {collected}"
    );
    assert!(
        !collected.contains("Boot"),
        "and nothing of the boot database: {collected}"
    );

    // The boot database saw none of it.
    let boot_instances: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sapiens.bb_workflow_instances")
            .fetch_one(boot.pool())
            .await?;
    assert_eq!(boot_instances, 0, "no instance ran in the boot database");
    Ok(())
}

#[tokio::test]
async fn the_profile_by_user_paths_ride_the_write_transaction() -> TestResult {
    let (db, _) = database().await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    let repository = ProfileRepository::new(db.pool().clone());

    // A read inside a write transaction sees the transaction's own row.
    let (fresh_user, _) = seed_user(&module, db.pool()).await?;
    let seen = backbone_orm::in_write_tx(db.pool(), async {
        backbone_orm::org_scope::execute_scoped(
            db.pool(),
            sqlx::query("INSERT INTO sapiens.profiles (user_id, first_name) VALUES ($1, 'Grace')")
                .bind(fresh_user),
        )
        .await?;
        let found = repository.find_by_user(fresh_user).await?;
        // Roll the insert back: only what the read saw matters.
        Err::<(), anyhow::Error>(anyhow::anyhow!(found
            .map(|p| p.first_name)
            .unwrap_or_default()))
    })
    .await;
    let seen = seen.err().map(|e| e.to_string()).unwrap_or_default();
    assert_eq!(seen, "Grace", "find_by_user reads on the write transaction");
    assert_eq!(
        profile_count(db.pool(), fresh_user).await?,
        0,
        "the insert rolled back"
    );

    // A delete inside a write transaction that rolls back is undone with it.
    let (kept_user, _) = seed_user(&module, db.pool()).await?;
    seed_profile(db.pool(), kept_user, "Kept").await?;
    let deleted = backbone_orm::in_write_tx(db.pool(), async {
        let deleted = repository.delete_by_user(kept_user).await?;
        Err::<(), anyhow::Error>(anyhow::anyhow!("{deleted}"))
    })
    .await;
    let deleted = deleted.err().map(|e| e.to_string()).unwrap_or_default();
    assert_eq!(
        deleted, "1",
        "delete_by_user deleted the row inside the transaction"
    );
    assert_eq!(
        profile_count(db.pool(), kept_user).await?,
        1,
        "the rolled-back delete left the profile"
    );
    Ok(())
}

#[tokio::test]
async fn a_staged_reset_request_carries_the_email_and_runs_the_engine() -> TestResult {
    let (db, unit) = database().await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    let (user, email) = seed_user(&module, db.pool()).await?;

    // A token created through the module's service, under a tenant's org scope, stages the
    // request event on the write's transaction.
    let dto = serde_json::from_value(json!({
        "user_id": user.to_string(),
        "token_hash": format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
        "expires_at": (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339(),
        "ip_address": "203.0.113.7",
    }))?;
    with_org_request_scope(
        db.pool(),
        OrgScope::for_unit_of_company(unit, Uuid::nil()),
        async { module.password_reset_token_service.create(dto).await },
    )
    .await??;

    let (event_id, aggregate_id, payload, org_unit): (Uuid, String, Value, Option<Uuid>) =
        sqlx::query_as(
            "SELECT id, aggregate_id, payload, org_unit_id FROM sapiens.outbox_events \
         WHERE event_type = 'PasswordResetRequestedEvent'",
        )
        .fetch_one(db.pool())
        .await?;
    assert_eq!(
        payload.get("email"),
        Some(&json!(email)),
        "the event carries the user's e-mail: {payload}"
    );
    assert_eq!(payload.get("user_id"), Some(&json!(user.to_string())));

    // Delivered to the engine, the request finds the user and mints a fresh token.
    let mut staged = record("PasswordResetRequestedEvent", &aggregate_id, unit, payload);
    staged.id = event_id;
    staged.aggregate_type = "PasswordResetToken".into();
    staged.org_unit_id = org_unit;
    module.background_tasks().deliver(staged).await?;

    let steps: Vec<String> = sqlx::query_scalar(
        "SELECT s.step FROM sapiens.bb_workflow_steps s \
         JOIN sapiens.bb_workflow_instances i ON i.id = s.instance_id \
         WHERE i.workflow = 'PasswordReset' ORDER BY s.seq",
    )
    .fetch_all(db.pool())
    .await?;
    let (status, last_error): (String, Option<String>) =
        sqlx::query_as("SELECT status, last_error FROM sapiens.bb_workflow_instances WHERE workflow = 'PasswordReset'")
            .fetch_one(db.pool())
            .await?;
    assert!(
        steps.iter().any(|s| s == "generate_reset_token"),
        "the run reached the token step, not the unknown-email branch: {steps:?} {status} {last_error:?}"
    );
    assert!(!steps.iter().any(|s| s == "log_unknown_email"), "{steps:?}");
    let tokens: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sapiens.password_reset_tokens WHERE user_id = $1")
            .bind(user)
            .fetch_one(db.pool())
            .await?;
    assert_eq!(
        tokens, 2,
        "the engine minted a token beside the requested one"
    );
    Ok(())
}
