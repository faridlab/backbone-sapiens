//! Signing up through the public forms, on a real Postgres (`DATABASE_URL`
//! names the server): every accepted sign-up leads to an account, a person
//! can get a new verification code, and an unverified account says so at
//! sign-in, while no answer tells a stranger which addresses have an account.

use std::time::Duration;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use backbone_sapiens::application::service::SignupMode;
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

const PASSWORD: &str = "Passw0rd-long";

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;
type Answer = (StatusCode, Value);

struct Fixture {
    db: TestDatabase,
    app: Router,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    async fn post(&self, path: &str, body: Value) -> Result<Answer, BoxError> {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))?;
        let response = self.app.clone().oneshot(request).await?;
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
        Ok((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }

    async fn sign_up(&self, email: &str, username: Option<&str>) -> Result<Answer, BoxError> {
        self.post(
            "/register",
            json!({
                "email": email,
                "password": PASSWORD,
                "confirm_password": PASSWORD,
                "accept_terms": true,
                "username": username,
            }),
        )
        .await
    }

    async fn sign_in(&self, email: &str, password: &str) -> Result<Answer, BoxError> {
        self.post("/login", json!({ "email": email, "password": password }))
            .await
    }

    async fn resend(&self, email: &str) -> Result<Answer, BoxError> {
        self.post("/resend-verification", json!({ "email": email }))
            .await
    }

    async fn verify(&self, email: &str, code: &str) -> Result<Answer, BoxError> {
        self.post("/verify-email", json!({ "email": email, "code": code }))
            .await
    }

    async fn username(&self, email: &str) -> Result<Option<String>, BoxError> {
        Ok(
            sqlx::query_scalar("SELECT username FROM users WHERE email = $1")
                .bind(email)
                .fetch_optional(self.pool())
                .await?,
        )
    }

    /// The codes of an address that can still verify it, as hashes.
    async fn codes(&self, email: &str) -> Result<Vec<String>, BoxError> {
        Ok(sqlx::query_scalar(
            "SELECT token FROM sapiens.email_verification_tokens \
             WHERE email = $1 AND status = 'pending'",
        )
        .bind(email)
        .fetch_all(self.pool())
        .await?)
    }

    /// The pending codes once they are others than `old`: a code is stored after the answer.
    async fn codes_other_than(&self, email: &str, old: &[String]) -> Result<Vec<String>, BoxError> {
        for _ in 0..250 {
            let codes = self.codes(email).await?;
            if !codes.is_empty() && codes != old {
                return Ok(codes);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        Err(format!("{email} got no new code").into())
    }

    /// Replace the code only its owner's mailbox holds by one the test knows.
    async fn know_code(&self, email: &str, code: &str) -> TestResult {
        sqlx::query(
            "UPDATE sapiens.email_verification_tokens SET token = $1 \
             WHERE email = $2 AND status = 'pending'",
        )
        .bind(crypto::hash_token(code))
        .bind(email)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Let the pause between two codes pass.
    async fn age_code(&self, email: &str) -> TestResult {
        sqlx::query(
            "UPDATE sapiens.email_verification_tokens \
             SET expires_at = expires_at - INTERVAL '3 minutes' WHERE email = $1",
        )
        .bind(email)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

async fn fixture() -> Result<Fixture, BoxError> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let m = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    m.signup_policy_service
        .set_signup_mode(SignupMode::Open)
        .await?;
    let app = create_public_auth_routes(PublicAuthState::new(
        m.auth_service.clone(),
        m.signup_policy_service.clone(),
        m.auth_throttle_service.clone(),
        m.device_trust_key_service.clone(),
    ));
    Ok(Fixture { db, app })
}

#[tokio::test]
async fn two_people_whose_addresses_start_the_same_both_get_an_account() -> TestResult {
    let f = fixture().await?;
    let first = f.sign_up("ayu@one.example", None).await?;
    let second = f.sign_up("ayu@two.example", None).await?;

    assert_eq!(first.0, StatusCode::ACCEPTED);
    assert_eq!(first, second);
    assert_eq!(f.username("ayu@one.example").await?.as_deref(), Some("ayu"));
    let other = f.username("ayu@two.example").await?.ok_or("no account")?;
    assert!(other.starts_with("ayu-"), "{other}");
    assert_eq!(f.codes("ayu@two.example").await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn an_address_that_is_no_username_still_gets_an_account() -> TestResult {
    let f = fixture().await?;
    let long = format!("{}@example.org", "a".repeat(60));
    for email in [
        "jo@example.org",
        "ayu+shop@example.org",
        "Ayu.W@example.org",
        "+++@example.org",
        long.as_str(),
    ] {
        let answer = f.sign_up(email, None).await?;
        assert_eq!(answer.0, StatusCode::ACCEPTED, "{email}: {}", answer.1);
        assert!(f.username(email).await?.is_some(), "{email} has no account");
    }
    assert_eq!(
        f.username("ayu+shop@example.org").await?.as_deref(),
        Some("ayu-shop")
    );
    assert_eq!(
        f.username("Ayu.W@example.org").await?.as_deref(),
        Some("ayu.w")
    );
    Ok(())
}

#[tokio::test]
async fn a_chosen_username_that_is_taken_is_refused_whoever_asks() -> TestResult {
    let f = fixture().await?;
    f.sign_up("ayu@one.example", Some("ayu")).await?;

    let new_address = f.sign_up("budi@example.org", Some("ayu")).await?;
    let known_address = f.sign_up("ayu@one.example", Some("ayu")).await?;

    assert_eq!(new_address.0, StatusCode::CONFLICT, "{}", new_address.1);
    assert_eq!(new_address.1["code"], "USERNAME_ALREADY_EXISTS");
    assert_eq!(new_address, known_address, "the answer reveals an address");
    assert_eq!(f.username("budi@example.org").await?, None);

    // A known address with a free username answers like a new one.
    let known_address = f.sign_up("ayu@one.example", Some("ayu.w")).await?;
    assert_eq!(known_address.0, StatusCode::ACCEPTED);
    Ok(())
}

#[tokio::test]
async fn a_chosen_username_that_breaks_the_rules_is_refused() -> TestResult {
    let f = fixture().await?;
    for username in ["jo", "ayu w", &"a".repeat(51)] {
        let answer = f.sign_up("ayu@example.org", Some(username)).await?;
        assert_eq!(
            answer.0,
            StatusCode::BAD_REQUEST,
            "{username}: {}",
            answer.1
        );
    }
    assert_eq!(f.username("ayu@example.org").await?, None);
    Ok(())
}

#[tokio::test]
async fn an_address_the_table_would_refuse_is_refused_by_the_form() -> TestResult {
    let f = fixture().await?;
    for email in [" ayu@example.org", "ayu w@example.org"] {
        let answer = f.sign_up(email, None).await?;
        assert_eq!(answer.0, StatusCode::BAD_REQUEST, "{email}: {}", answer.1);
    }
    Ok(())
}

/// An address registered between the form's look and the insert is refused by a
/// unique index. A deleted account and an index that counts it stand in for that.
#[tokio::test]
async fn an_address_only_the_index_refuses_is_answered_like_a_new_one() -> TestResult {
    let f = fixture().await?;
    let new = f.sign_up("ayu@example.org", None).await?;
    sqlx::query("UPDATE users SET metadata = jsonb_set(metadata, '{deleted_at}', to_jsonb(NOW()))")
        .execute(f.pool())
        .await?;
    sqlx::query("CREATE UNIQUE INDEX every_email ON users (email)")
        .execute(f.pool())
        .await?;

    assert_eq!(f.sign_up("ayu@example.org", None).await?, new);
    let accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(f.pool())
        .await?;
    assert_eq!(accounts, 1);
    Ok(())
}

#[tokio::test]
async fn a_new_code_replaces_the_old_one_and_verifies() -> TestResult {
    let f = fixture().await?;
    let email = "ayu@example.org";
    f.sign_up(email, None).await?;
    f.know_code(email, "111111").await?;
    // Used up: this code no longer verifies, not even when typed right.
    sqlx::query("UPDATE sapiens.email_verification_tokens SET attempts = max_attempts")
        .execute(f.pool())
        .await?;
    assert_eq!(f.verify(email, "111111").await?.0, StatusCode::BAD_REQUEST);

    let answer = f.resend(email).await?;
    assert_eq!(answer.0, StatusCode::OK, "{}", answer.1);
    let old = [crypto::hash_token("111111")];
    assert_eq!(f.codes_other_than(email, &old).await?.len(), 1);

    f.know_code(email, "222222").await?;
    assert_eq!(f.verify(email, "222222").await?.0, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn asking_again_at_once_keeps_the_code_that_was_just_mailed() -> TestResult {
    let f = fixture().await?;
    let email = "ayu@example.org";
    f.sign_up(email, None).await?;
    let mailed = f.codes(email).await?;

    f.resend(email).await?;
    // Long enough for a new code to be stored, many times over.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(f.codes(email).await?, mailed);

    f.age_code(email).await?;
    f.resend(email).await?;
    f.codes_other_than(email, &mailed).await?;
    Ok(())
}

#[tokio::test]
async fn asking_for_a_code_answers_the_same_for_every_address() -> TestResult {
    let f = fixture().await?;
    for email in [
        "waiting@example.org",
        "broken@example.org",
        "verified@example.org",
    ] {
        f.sign_up(email, None).await?;
        f.age_code(email).await?;
    }
    sqlx::query("UPDATE users SET email_verified = TRUE WHERE email = 'verified@example.org'")
        .execute(f.pool())
        .await?;

    let unknown = f.resend("nobody@example.org").await?;
    assert_eq!(unknown.0, StatusCode::OK, "{}", unknown.1);
    assert_eq!(f.resend("waiting@example.org").await?, unknown);
    assert_eq!(f.resend("verified@example.org").await?, unknown);

    // A code that cannot be stored must not answer differently either.
    sqlx::query(
        "ALTER TABLE sapiens.email_verification_tokens \
         ADD CONSTRAINT refuse_new_codes CHECK (FALSE) NOT VALID",
    )
    .execute(f.pool())
    .await?;
    assert_eq!(f.resend("broken@example.org").await?, unknown);
    Ok(())
}

#[tokio::test]
async fn asking_for_codes_is_limited_per_address() -> TestResult {
    let f = fixture().await?;
    for _ in 0..3 {
        assert_eq!(f.resend("ayu@example.org").await?.0, StatusCode::OK);
    }
    let refused = f.resend("ayu@example.org").await?;
    assert_eq!(refused.0, StatusCode::TOO_MANY_REQUESTS);
    // Its count is its own: the other forms still answer this address.
    assert_eq!(
        f.sign_up("ayu@example.org", None).await?.0,
        StatusCode::ACCEPTED
    );
    Ok(())
}

#[tokio::test]
async fn an_unverified_account_says_so_only_after_the_right_password() -> TestResult {
    let f = fixture().await?;
    f.sign_up("ayu@example.org", None).await?;

    let right = f.sign_in("ayu@example.org", PASSWORD).await?;
    let wrong = f.sign_in("ayu@example.org", "Wr0ng-password").await?;
    let unknown = f.sign_in("nobody@example.org", PASSWORD).await?;

    assert_eq!(right.0, StatusCode::FORBIDDEN, "{}", right.1);
    assert_eq!(right.1["code"], "EMAIL_NOT_VERIFIED");
    assert_eq!(wrong.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, unknown);
    Ok(())
}
