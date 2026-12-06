//! A database refusal of a role restore answers as a typed violation, never a 500.
//!
//! A composing service may refuse, in the database, to bring a soft-deleted role back (a trigger
//! that raises a check violation naming its constraint, as a platform-role guard does). The
//! generic restore route must answer that refusal as the client error it is, carrying the
//! constraint's code, exactly as a create or an update refused by the same trigger does.
//!
//! The role may have been soft-deleted by the module or by an operator in SQL, who writes
//! `deleted_at` in Postgres's text form (`2026-12-06 17:00:00.17+07`). The module used to fail to
//! decode such a row, so the restore answered 500 before the database could refuse it.
//!
//! Every test gets its own migrated database from `backbone-testing` (`DATABASE_URL` names the
//! server).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::{Extension, Router};
use backbone_auth::middleware::AuthContext;
use backbone_sapiens::presentation::dto::CreateRoleDto;
use backbone_sapiens::SapiensModule;
use backbone_testing::TestDb;
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// A trigger that refuses to bring back a soft-deleted role named `GUARDED_*`, the way a
/// composing service's own guard refuses it: a check violation on a named constraint.
const RESTORE_GUARD: &str = r#"
CREATE FUNCTION refuse_guarded_role_restore() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF (OLD.metadata ->> 'deleted_at') IS NOT NULL
       AND (NEW.metadata ->> 'deleted_at') IS NULL
       AND NEW.name LIKE 'GUARDED\_%' THEN
        RAISE EXCEPTION 'guarded_role_restore: this role is restored by an operator'
            USING ERRCODE = 'check_violation',
                  CONSTRAINT = 'guarded_role_restore',
                  TABLE = 'roles', COLUMN = 'name';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER trg_refuse_guarded_role_restore BEFORE UPDATE ON roles
FOR EACH ROW EXECUTE FUNCTION refuse_guarded_role_restore();
"#;

/// How the role was soft-deleted before the restore is tried.
enum SoftDelete {
    /// Through the module's own service.
    ByTheModule,
    /// By an operator in SQL, stamping `deleted_at` with `now()::text`.
    ByAnOperatorInSql,
}

/// Soft-delete a guarded role as `how` says, try to restore it through the generic route, and
/// answer the route's status and body, and whether the role came back.
async fn restore_a_guarded_role(
    how: SoftDelete,
) -> Result<(StatusCode, Value, bool), Box<dyn std::error::Error + Send + Sync>> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    sqlx::raw_sql(RESTORE_GUARD).execute(db.pool()).await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;

    let name = format!("GUARDED_{}", &Uuid::new_v4().simple().to_string()[..8]).to_uppercase();
    let role = module
        .role_service
        .create(CreateRoleDto {
            name,
            description: None,
            is_default: false,
        })
        .await?;
    let id = role.id.to_string();
    match how {
        SoftDelete::ByTheModule => {
            assert!(
                module.role_service.soft_delete(&id).await?,
                "the role is soft-deleted"
            );
        }
        SoftDelete::ByAnOperatorInSql => {
            sqlx::query(
                "UPDATE roles SET metadata = jsonb_set(metadata, '{deleted_at}', to_jsonb(now()::text)) \
                 WHERE id = $1::uuid",
            )
            .bind(&id)
            .execute(db.pool())
            .await?;
        }
    }

    let mut admin = AuthContext::new(Uuid::new_v4().to_string());
    admin.permissions = vec!["role:restore".into()];
    let app: Router = module.routes().layer(Extension(admin));
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/roles/{id}/restore"))
                .body(Body::empty())?,
        )
        .await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let live: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM roles WHERE id = $1::uuid AND (metadata ->> 'deleted_at') IS NULL",
    )
    .bind(&id)
    .fetch_one(db.pool())
    .await?;
    Ok((status, body, live > 0))
}

fn assert_refused(status: StatusCode, body: &Value, restored: bool) {
    assert!(
        status.is_client_error(),
        "a refused restore answers a client error, not {status}: {body}"
    );
    assert!(
        body.to_string().contains("guarded_role_restore"),
        "the answer names the refusal's code: {body}"
    );
    assert!(!restored, "the refused restore left the role deleted");
}

#[tokio::test]
async fn a_refused_restore_of_a_role_the_module_deleted_answers_the_violation() -> TestResult {
    let (status, body, restored) = restore_a_guarded_role(SoftDelete::ByTheModule).await?;
    assert_refused(status, &body, restored);
    Ok(())
}

#[tokio::test]
async fn a_refused_restore_of_a_role_deleted_in_sql_answers_the_violation() -> TestResult {
    let (status, body, restored) = restore_a_guarded_role(SoftDelete::ByAnOperatorInSql).await?;
    assert_refused(status, &body, restored);
    Ok(())
}
