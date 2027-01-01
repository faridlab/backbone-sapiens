//! `POST /reset-password` against brute force, on a real Postgres.
//!
//! Every test gets its own migrated database from `backbone-testing`
//! (`DATABASE_URL` names the server). A reset code is six digits and lives
//! fifteen minutes, so the route must not let anyone try codes freely:
//!
//! - RESET-1: wrong codes are refused with one neutral answer, then the route
//!   throttles per submitted address and per client address.
//! - RESET-2: a code is bound to the account it was issued for: naming another
//!   address redeems nothing, and a request without an address is refused
//!   with a 400 that names the missing `email`.
//! - RESET-3: five refused codes for an address burn that account's pending
//!   code, so even the right code is refused afterwards.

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

const PASSWORD: &str = "Passw0rd-long";
const NEW_PASSWORD: &str = "ResetPassw0rd-9";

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

/// An active, verified user who signs in with [`PASSWORD`]. Answers id and email.
async fn seed_user(pool: &PgPool) -> Result<(Uuid, String), BoxError> {
    let tag = Uuid::new_v4().simple().to_string();
    let email = format!("reset-{tag}@example.org");
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("rst{}", &tag[..12]))
    .bind(&email)
    .bind(crypto::hash_password(PASSWORD)?)
    .fetch_one(pool)
    .await?;
    Ok((id, email))
}

/// Store a pending reset code for `user`, hashed the way `forgot_password`
/// stores it; answers the row id.
async fn seed_reset_code(pool: &PgPool, user: Uuid, code: &str) -> Result<Uuid, BoxError> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO sapiens.password_reset_tokens \
         (id, user_id, token_hash, expires_at, is_used, metadata) \
         VALUES (gen_random_uuid(), $1, $2, NOW() + INTERVAL '15 minutes', false, '{}'::jsonb) \
         RETURNING id",
    )
    .bind(user)
    .bind(crypto::hash_token(code))
    .fetch_one(pool)
    .await?;
    Ok(id)
}

async fn code_is_used(pool: &PgPool, row: Uuid) -> Result<bool, BoxError> {
    Ok(
        sqlx::query_scalar("SELECT is_used FROM sapiens.password_reset_tokens WHERE id = $1")
            .bind(row)
            .fetch_one(pool)
            .await?,
    )
}

async fn password_unchanged(pool: &PgPool, user: Uuid) -> Result<bool, BoxError> {
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(user)
        .fetch_one(pool)
        .await?;
    Ok(crypto::verify_password(PASSWORD, &hash)?)
}

async fn post_from(app: Router, ip: &str, body: Value) -> Result<(StatusCode, Value), BoxError> {
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/reset-password")
                .header("content-type", "application/json")
                .header("x-forwarded-for", ip)
                .body(Body::from(body.to_string()))?,
        )
        .await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    Ok((status, serde_json::from_slice(&bytes).unwrap_or(Value::Null)))
}

fn reset_body(email: Option<&str>, code: &str) -> Value {
    let mut body = json!({
        "token": code,
        "new_password": NEW_PASSWORD,
        "confirm_password": NEW_PASSWORD,
    });
    if let (Some(email), Some(map)) = (email, body.as_object_mut()) {
        map.insert("email".into(), json!(email));
    }
    body
}

/// A six-digit code other than `right`.
fn wrong_code(right: &str, n: u32) -> String {
    let code = format!("{:06}", 100_000 + n);
    if code == right {
        format!("{:06}", 200_000 + n)
    } else {
        code
    }
}

#[tokio::test]
async fn reset_1_wrong_codes_are_refused_neutrally_then_throttled_per_address() -> TestResult {
    let fx = fixture().await?;
    let (_, email) = seed_user(fx.pool()).await?;
    let app = fx.public_router();

    let mut refusals = Vec::new();
    let mut throttled_at = None;
    for n in 0..15u32 {
        // A new client address every time: only the per-address budget applies.
        let ip = format!("10.20.0.{n}");
        let (status, body) = post_from(app.clone(), &ip, reset_body(Some(&email), &wrong_code("", n))).await?;
        if status == StatusCode::TOO_MANY_REQUESTS {
            throttled_at = Some(n);
            break;
        }
        assert_eq!(status, StatusCode::BAD_REQUEST, "attempt {n}: {body}");
        refusals.push(body);
    }
    let throttled_at = throttled_at.ok_or("fifteen wrong codes for one address were never throttled")?;
    assert!(throttled_at <= 10, "throttled only after {throttled_at} attempts");
    assert!(
        refusals.windows(2).all(|w| w[0] == w[1]),
        "every refusal is the same answer: {refusals:?}"
    );

    // An address with no account answers exactly as a wrong code does.
    let (status, unknown) = post_from(
        app.clone(),
        "10.21.0.1",
        reset_body(Some("nobody-here@example.org"), "123456"),
    )
    .await?;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(Some(&unknown), refusals.first(), "no oracle for which accounts exist");
    Ok(())
}

#[tokio::test]
async fn reset_1_wrong_codes_from_one_client_address_are_throttled() -> TestResult {
    let fx = fixture().await?;
    let app = fx.public_router();

    let mut throttled_at = None;
    for n in 0..40u32 {
        // A new address every time from one client: only the per-IP budget applies.
        let email = format!("spray-{n}@example.org");
        let (status, _) = post_from(app.clone(), "10.30.0.1", reset_body(Some(&email), "123456")).await?;
        if status == StatusCode::TOO_MANY_REQUESTS {
            throttled_at = Some(n);
            break;
        }
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let throttled_at = throttled_at.ok_or("forty attempts from one client address were never throttled")?;
    assert!(throttled_at <= 30, "throttled only after {throttled_at} attempts");
    Ok(())
}

#[tokio::test]
async fn reset_2_a_code_cannot_be_redeemed_for_another_account_or_without_an_address() -> TestResult {
    let fx = fixture().await?;
    let (alice, alice_email) = seed_user(fx.pool()).await?;
    let (bob, bob_email) = seed_user(fx.pool()).await?;
    let code = "482913";
    let row = seed_reset_code(fx.pool(), alice, code).await?;
    let app = fx.public_router();

    // Alice's code, naming Bob: refused, nothing changes for either account.
    let (status, body) = post_from(app.clone(), "10.40.0.1", reset_body(Some(&bob_email), code)).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(password_unchanged(fx.pool(), alice).await?, "alice's password is untouched");
    assert!(password_unchanged(fx.pool(), bob).await?, "bob's password is untouched");
    assert!(!code_is_used(fx.pool(), row).await?, "the code is not spent");

    // Alice's code, naming no one: a 400 that names the missing field.
    let (status, body) = post_from(app.clone(), "10.40.0.2", reset_body(None, code)).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.to_string().contains("email"), "the refusal names `email`: {body}");
    assert!(password_unchanged(fx.pool(), alice).await?, "alice's password is untouched");
    assert!(!code_is_used(fx.pool(), row).await?, "the code is not spent");

    // Alice's code, naming Alice: the reset goes through.
    let (status, body) = post_from(app.clone(), "10.40.0.3", reset_body(Some(&alice_email), code)).await?;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!password_unchanged(fx.pool(), alice).await?, "alice's password changed");
    assert!(code_is_used(fx.pool(), row).await?, "the code is spent");
    Ok(())
}

#[tokio::test]
async fn reset_3_five_refused_codes_burn_the_pending_code() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let code = "731905";
    let row = seed_reset_code(fx.pool(), user, code).await?;
    let app = fx.public_router();

    for n in 0..5u32 {
        let ip = format!("10.50.0.{n}");
        let (status, body) = post_from(app.clone(), &ip, reset_body(Some(&email), &wrong_code(code, n))).await?;
        assert_eq!(status, StatusCode::BAD_REQUEST, "attempt {n}: {body}");
    }
    assert!(code_is_used(fx.pool(), row).await?, "five refusals burn the pending code");

    let (status, body) = post_from(app.clone(), "10.50.1.1", reset_body(Some(&email), code)).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "the burned code is refused: {body}");
    assert!(password_unchanged(fx.pool(), user).await?, "the password is untouched");
    Ok(())
}

#[tokio::test]
async fn reset_3_fewer_than_five_refusals_keep_the_code() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let code = "604218";
    let row = seed_reset_code(fx.pool(), user, code).await?;
    let app = fx.public_router();

    for n in 0..4u32 {
        let ip = format!("10.60.0.{n}");
        let (status, _) = post_from(app.clone(), &ip, reset_body(Some(&email), &wrong_code(code, n))).await?;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(!code_is_used(fx.pool(), row).await?, "four refusals leave the code pending");

    let (status, body) = post_from(app.clone(), "10.60.1.1", reset_body(Some(&email), code)).await?;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!password_unchanged(fx.pool(), user).await?, "the password changed");
    Ok(())
}

#[tokio::test]
async fn a_reset_spends_every_other_code_of_the_account_and_of_no_other() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let (other, _) = seed_user(fx.pool()).await?;
    let app = fx.public_router();
    seed_reset_code(fx.pool(), user, "111222").await?;
    seed_reset_code(fx.pool(), user, "333444").await?;
    let others = seed_reset_code(fx.pool(), other, "555666").await?;

    let (status, body) = post_from(app.clone(), "10.70.0.1", reset_body(Some(&email), "333444")).await?;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = post_from(app, "10.70.0.2", reset_body(Some(&email), "111222")).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(!code_is_used(fx.pool(), others).await?);
    Ok(())
}

#[tokio::test]
async fn a_changed_password_spends_the_open_codes_of_the_account_and_of_no_other() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let (other, _) = seed_user(fx.pool()).await?;
    let code = seed_reset_code(fx.pool(), user, "111222").await?;
    let others = seed_reset_code(fx.pool(), other, "555666").await?;

    let auth = &fx.module.auth_service;
    let refused = auth.change_password(user, &email, "not-the-password", "Changed-passw0rd1", "Changed-passw0rd1", None).await;
    assert!(refused.is_err());
    assert!(!code_is_used(fx.pool(), code).await?, "a refused change spends nothing");

    auth.change_password(user, &email, PASSWORD, "Changed-passw0rd1", "Changed-passw0rd1", None).await?;
    let (status, body) = post_from(fx.public_router(), "10.80.0.1", reset_body(Some(&email), "111222")).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(!code_is_used(fx.pool(), others).await?);
    Ok(())
}
