//! `POST /forgot-password` when the reset code cannot be stored, on a real
//! Postgres.
//!
//! A reset code is only worth mailing once it is stored: a mailed code that
//! the database never saw can never be redeemed. The route must also keep its
//! one neutral answer, so a stored-or-not difference never tells a caller
//! whether an address has an account.
//!
//! The module builds its mail adapter from `SMTP_HOST` / `SMTP_PORT`, so the
//! test points them at a local listener that counts connections: one
//! connection is one mail attempted. The code is stored and mailed after the
//! answer, so the test waits for both. The mail adapter can block its thread
//! while it sends, so the test runs on a multi-threaded runtime to let the
//! listener answer.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

/// A mail server that only counts the connections made to it, and hangs up on
/// each: the mail adapter logs the failed send and carries on.
async fn counting_smtp() -> Result<Arc<AtomicUsize>, BoxError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = connections.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            drop(socket);
        }
    });
    std::env::set_var("SMTP_HOST", "127.0.0.1");
    std::env::set_var("SMTP_PORT", port.to_string());
    Ok(connections)
}

struct Fixture {
    db: TestDatabase,
    module: SapiensModule,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    fn public_router(&self) -> Router {
        let m = &self.module;
        create_public_auth_routes(PublicAuthState::new(
            m.auth_service.clone(),
            m.signup_policy_service.clone(),
            m.auth_throttle_service.clone(),
            m.device_trust_key_service.clone(),
        ))
    }
}

async fn fixture() -> Result<Fixture, BoxError> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    Ok(Fixture { db, module })
}

/// An active, verified user. Answers id and email.
async fn seed_user(pool: &PgPool) -> Result<(Uuid, String), BoxError> {
    let tag = Uuid::new_v4().simple().to_string();
    let email = format!("forgot-{tag}@example.org");
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("fgt{}", &tag[..12]))
    .bind(&email)
    .bind(crypto::hash_password("Passw0rd-long")?)
    .fetch_one(pool)
    .await?;
    Ok((id, email))
}

async fn stored_codes(pool: &PgPool, user: Uuid) -> Result<i64, BoxError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM sapiens.password_reset_tokens WHERE user_id = $1")
            .bind(user)
            .fetch_one(pool)
            .await?,
    )
}

/// Wait until `mails` attempts were made.
async fn mailed(counter: &AtomicUsize, mails: usize) -> bool {
    for _ in 0..250 {
        if counter.load(Ordering::SeqCst) >= mails {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

async fn forgot(app: &Router, ip: &str, email: &str) -> Result<(StatusCode, Value), BoxError> {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/forgot-password")
                .header("content-type", "application/json")
                .header("x-forwarded-for", ip)
                .body(Body::from(json!({ "email": email }).to_string()))?,
        )
        .await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forgot_password_mails_no_code_it_could_not_store_and_answers_the_same() -> TestResult {
    let mails = counting_smtp().await?;
    let fx = fixture().await?;
    let (healthy, healthy_email) = seed_user(fx.pool()).await?;
    let (broken, broken_email) = seed_user(fx.pool()).await?;
    let app = fx.public_router();

    // Control: with a working store the code is stored and mailed.
    let (status, answer) = forgot(&app, "10.60.0.1", &healthy_email).await?;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(mailed(&mails, 1).await, "the stored code is mailed");
    assert_eq!(
        stored_codes(fx.pool(), healthy).await?,
        1,
        "the code is stored"
    );

    // Storing now fails for every new row (a rule the database enforces on
    // insert, the way a full disk or a lost connection would refuse it).
    sqlx::query(
        "ALTER TABLE sapiens.password_reset_tokens \
         ADD CONSTRAINT refuse_new_codes CHECK (false) NOT VALID",
    )
    .execute(fx.pool())
    .await?;

    let (status, refused) = forgot(&app, "10.60.0.2", &broken_email).await?;
    // Long enough for the mail the control needed, many times over.
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(
        stored_codes(fx.pool(), broken).await?,
        0,
        "nothing was stored"
    );
    assert_eq!(
        mails.load(Ordering::SeqCst),
        1,
        "no mail carries a code that was never stored"
    );

    // The answer is the one an unknown address gets: a failed store is no
    // oracle for which accounts exist.
    let (unknown_status, unknown) = forgot(&app, "10.60.0.3", "nobody-here@example.org").await?;
    assert_eq!(unknown_status, StatusCode::OK, "{unknown}");
    assert_eq!(status, unknown_status, "same status as an unknown address");
    assert_eq!(refused, unknown, "same body as an unknown address");
    assert_eq!(
        mails.load(Ordering::SeqCst),
        1,
        "an unknown address is not mailed"
    );
    Ok(())
}
