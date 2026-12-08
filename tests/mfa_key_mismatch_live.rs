//! Two-factor enrolment when `CREDENTIAL_MASTER_KEY` no longer opens the
//! stored seeds, against a real Postgres.
//!
//! A replaced key leaves every sealed seed unreadable: sign-in already fails
//! closed. Enrolment must fail closed too (MFA-12, `enrolment_needs_openable_seeds`
//! in `schema/hooks/two_factor.hook.yaml`), or people would enrol under a key
//! that is about to be put back, and be locked out when it is. A system with no
//! confirmed seed yet has nothing to compare against, and enrols.
//!
//! The key is read from the process environment, so this file is its own test
//! binary and its tests take turns on one lock while they change it.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::{Extension, Router};
use backbone_auth::middleware::AuthContext;
use backbone_sapiens::application::service::{ClientInfo, MfaError, MfaService};
use backbone_sapiens::domain::mfa::totp::{step_at, TotpSeed};
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::presentation::http::{create_mfa_routes, MfaRoutesState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use chrono::Utc;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::{Mutex, MutexGuard};
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

const KEY_A: &str = "0123456789abcdef0123456789abcdef";
const KEY_B: &str = "fedcba9876543210fedcba9876543210";

/// Held while a test sets and relies on the process-wide key.
static KEY_LOCK: Mutex<()> = Mutex::const_new(());

async fn use_key(key: &str) -> MutexGuard<'static, ()> {
    let guard = KEY_LOCK.lock().await;
    std::env::set_var("CREDENTIAL_MASTER_KEY", key);
    guard
}

fn set_key(key: &str) {
    std::env::set_var("CREDENTIAL_MASTER_KEY", key);
}

fn client() -> ClientInfo {
    ClientInfo {
        ip: "10.9.5.1".into(),
        user_agent: Some("mfa-key-mismatch-test".into()),
    }
}

fn code_now(secret: &str) -> String {
    let seed = TotpSeed::from_base32(secret).expect("the secret is base32");
    let now = u64::try_from(Utc::now().timestamp()).expect("after 1970");
    seed.code_at_step(step_at(now)).as_digits()
}

struct Fixture {
    db: TestDatabase,
    module: SapiensModule,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    fn mfa(&self) -> &MfaService {
        &self.module.mfa_service
    }

    /// The self-service routes, signed in as `user`.
    fn routes_for(&self, user: Uuid) -> Router {
        create_mfa_routes(MfaRoutesState::new(
            self.module.mfa_service.clone(),
            self.module.auth_throttle_service.clone(),
        ))
        .layer(Extension(AuthContext::new(user.to_string())))
    }
}

async fn fixture() -> Result<Fixture, Box<dyn std::error::Error + Send + Sync>> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    Ok(Fixture { db, module })
}

async fn seed_user(pool: &PgPool) -> Result<Uuid, Box<dyn std::error::Error + Send + Sync>> {
    let tag = Uuid::new_v4().simple().to_string();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("mk{}", &tag[..12]))
    .bind(format!("mk-{tag}@example.org"))
    .bind(crypto::hash_password("Passw0rd-long")?)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Enrol `user` to a confirmed authenticator under the current key.
async fn enrol(fx: &Fixture, user: Uuid) -> TestResult {
    let start = fx.mfa().start_enrolment(user, None, &client()).await?;
    fx.mfa()
        .confirm_enrolment(user, &code_now(&start.secret), &client())
        .await?;
    Ok(())
}

async fn devices_of(pool: &PgPool, user: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM sapiens.mfa_devices WHERE user_id = $1")
        .bind(user)
        .fetch_one(pool)
        .await
}

async fn post_enrolment(
    app: Router,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error + Send + Sync>> {
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mfa/enrolment")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "device_name": "Phone" }).to_string()))?,
        )
        .await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

#[tokio::test]
async fn a_replaced_key_refuses_enrolment_with_503_and_writes_nothing() -> TestResult {
    let _key = use_key(KEY_A).await;
    let fx = fixture().await?;
    let enrolled = seed_user(fx.pool()).await?;
    enrol(&fx, enrolled).await?;
    let newcomer = seed_user(fx.pool()).await?;

    set_key(KEY_B);
    assert!(
        matches!(
            fx.mfa().start_enrolment(newcomer, None, &client()).await,
            Err(MfaError::SecretStoreUnavailable)
        ),
        "the service refuses enrolment while the stored seeds do not open"
    );
    let (status, body) = post_enrolment(fx.routes_for(newcomer)).await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["code"], "MFA_SECRET_STORE_UNAVAILABLE", "{body}");
    assert!(
        body.get("secret").is_none(),
        "no secret is answered: {body}"
    );
    assert_eq!(
        devices_of(fx.pool(), newcomer).await?,
        0,
        "no pending device is written under the replaced key"
    );
    Ok(())
}

#[tokio::test]
async fn the_key_that_sealed_the_seeds_enrols() -> TestResult {
    let _key = use_key(KEY_A).await;
    let fx = fixture().await?;
    enrol(&fx, seed_user(fx.pool()).await?).await?;
    let newcomer = seed_user(fx.pool()).await?;

    let (status, body) = post_enrolment(fx.routes_for(newcomer)).await?;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["secret"].is_string(), "{body}");
    assert_eq!(devices_of(fx.pool(), newcomer).await?, 1);
    Ok(())
}

#[tokio::test]
async fn a_system_without_confirmed_seeds_enrols_under_any_key() -> TestResult {
    let _key = use_key(KEY_B).await;
    let fx = fixture().await?;
    let first = seed_user(fx.pool()).await?;

    let (status, body) = post_enrolment(fx.routes_for(first)).await?;
    assert_eq!(status, StatusCode::OK, "a fresh system enrols: {body}");

    // A pending enrolment under another key does not hold the next person back:
    // only confirmed seeds decide, since a pending one is replaced or expires.
    set_key(KEY_A);
    let second = seed_user(fx.pool()).await?;
    let (status, body) = post_enrolment(fx.routes_for(second)).await?;
    assert_eq!(status, StatusCode::OK, "{body}");
    Ok(())
}
