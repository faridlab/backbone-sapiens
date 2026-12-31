//! The refresh cookie of a browser, on a real Postgres (`DATABASE_URL` names the
//! server): which older sign-in a new one ends, and one cookie per app.

use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, HeaderValue, Request, StatusCode};
use axum::response::IntoResponse;
use axum::Router;
use backbone_sapiens::application::service::{
    ClientInfo, MfaPolicy, MfaPolicyError, MfaRequirement, MfaSubject, OptionalMfa,
};
use backbone_sapiens::domain::mfa::totp::{step_at, TotpSeed};
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::infrastructure::auth::refresh_cookie::RefreshCookies;
use backbone_sapiens::infrastructure::persistence::SessionRepository;
use backbone_sapiens::presentation::http::{
    create_public_auth_routes, PublicAuthState, RefreshAttempt, RefreshCheck, RefreshRefusal,
};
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
const CONSOLE: &str = "https://console.example.org";
const SELLER: &str = "https://seller.example.org";
const FOREIGN: &str = "https://evil.example.net";
const PLAIN: &str = "sapiens_refresh";

struct Fixture {
    db: TestDatabase,
    module: Arc<SapiensModule>,
    ada: String,
    budi: String,
}

struct Answer {
    status: StatusCode,
    body: Value,
    /// Every `Set-Cookie`: name, value, and the whole header.
    cookies: Vec<(String, String, String)>,
}

impl Answer {
    fn armed(&self, name: &str) -> Result<String, BoxError> {
        self.cookies
            .iter()
            .find(|(n, value, _)| n == name && !value.is_empty())
            .map(|(_, value, _)| value.clone())
            .ok_or_else(|| format!("no {name} in {:?} {}", self.cookies, self.body).into())
    }

    fn cleared(&self) -> Vec<&str> {
        self.cookies
            .iter()
            .filter(|(_, value, raw)| value.is_empty() && raw.contains("Max-Age=0"))
            .map(|(name, _, _)| name.as_str())
            .collect()
    }
}

/// One cookie shared by both origins, as a host without named apps has it.
fn shared() -> Result<RefreshCookies, BoxError> {
    let origins = vec![CONSOLE.into(), SELLER.into()];
    Ok(RefreshCookies::new("/auth".into(), origins)?)
}

/// The console keeps the default name; the seller app has its own.
fn seller_named() -> Result<RefreshCookies, BoxError> {
    Ok(RefreshCookies::new("/auth".into(), vec![CONSOLE.into()])?
        .with_app("seller", vec![SELLER.into()])?)
}

fn both_named() -> Result<RefreshCookies, BoxError> {
    Ok(RefreshCookies::new("/auth".into(), vec![])?
        .with_app("console", vec![CONSOLE.into()])?
        .with_app("seller", vec![SELLER.into()])?)
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    fn app(&self, cookies: RefreshCookies) -> Router {
        create_public_auth_routes(self.auth_state(cookies))
    }

    fn auth_state(&self, cookies: RefreshCookies) -> PublicAuthState {
        let m = &self.module;
        PublicAuthState::new(
            m.auth_service.clone(),
            m.signup_policy_service.clone(),
            m.auth_throttle_service.clone(),
            m.device_trust_key_service.clone(),
        )
        .with_refresh_cookies(cookies)
    }

    async fn sign_in(&self, email: &str) -> Result<String, BoxError> {
        let tokens = self
            .module
            .auth_service
            .login(email, PASSWORD, false, &ClientInfo::unknown())
            .await?
            .tokens()
            .ok_or("no second step here")?;
        Ok(tokens.refresh_token)
    }

    /// Whether the row a token names is live, and why not.
    async fn state(&self, token: &str) -> Result<(bool, Option<String>), sqlx::Error> {
        sqlx::query_as(
            "SELECT revoked_at IS NULL, end_reason::text FROM sapiens.sessions WHERE token_hash = $1",
        )
        .bind(crypto::hash_token(token))
        .fetch_one(self.pool())
        .await
    }

    async fn live(&self, token: &str) -> Result<bool, sqlx::Error> {
        Ok(self.state(token).await?.0)
    }

    async fn live_rows(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("SELECT count(*) FROM sapiens.sessions WHERE revoked_at IS NULL")
            .fetch_one(self.pool())
            .await
    }
}

struct EnrolmentRequired;

#[async_trait::async_trait]
impl MfaPolicy for EnrolmentRequired {
    async fn requirement(&self, _: &MfaSubject<'_>) -> Result<MfaRequirement, MfaPolicyError> {
        Ok(MfaRequirement::Required { grace_until: None })
    }
}

async fn fixture() -> Result<Fixture, BoxError> {
    fixture_with(Arc::new(OptionalMfa)).await
}

async fn fixture_with(policy: Arc<dyn MfaPolicy>) -> Result<Fixture, BoxError> {
    static KEY: Once = Once::new();
    KEY.call_once(|| {
        std::env::set_var("CREDENTIAL_MASTER_KEY", "0123456789abcdef0123456789abcdef");
    });
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = Arc::new(
        SapiensModule::builder()
            .with_database(db.pool().clone())
            .with_mfa_policy(policy)
            .build()?,
    );
    let hash = crypto::hash_password(PASSWORD)?;
    for name in ["ada", "budi"] {
        sqlx::query(
            "INSERT INTO users (username, email, password_hash, status, email_verified) \
             VALUES ($1, $1 || '@example.org', $2, 'active', TRUE)",
        )
        .bind(name)
        .bind(&hash)
        .execute(db.pool())
        .await?;
    }
    Ok(Fixture {
        db,
        module,
        ada: "ada@example.org".into(),
        budi: "budi@example.org".into(),
    })
}

async fn post(
    app: &Router,
    path: &str,
    origin: Option<&str>,
    cookies: &[(&str, &str)],
    body: Value,
) -> Result<Answer, BoxError> {
    let mut request = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        // Its own throttle bucket per request.
        .header("x-forwarded-for", Uuid::new_v4().to_string());
    if let Some(origin) = origin {
        request = request.header(header::ORIGIN, origin);
    }
    for (name, value) in cookies {
        request = request.header(header::COOKIE, format!("{name}={value}"));
    }
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let response = app.clone().oneshot(request.body(body)?).await?;
    let status = response.status();
    let cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(HeaderValue::to_str)
        .map(|raw| {
            let raw = raw?;
            let (name, rest) = raw.split_once('=').ok_or("a cookie without a value")?;
            let value = rest.split(';').next().unwrap_or_default();
            Ok((name.to_string(), value.to_string(), raw.to_string()))
        })
        .collect::<Result<_, BoxError>>()?;
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
    Ok(Answer {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        cookies,
    })
}

fn credentials(email: &str) -> Value {
    json!({ "email": email, "password": PASSWORD })
}

// ── SESSION-9: a new sign-in ends the one whose cookie it replaces ──────────

#[tokio::test]
async fn session_9_a_sign_in_ends_the_one_whose_cookie_it_replaces() -> TestResult {
    let f = fixture().await?;
    let app = f.app(shared()?);
    for email in [&f.ada, &f.budi] {
        let replaced = f.sign_in(&f.ada).await?;
        let elsewhere = f.sign_in(&f.ada).await?;

        let answer = post(
            &app,
            "/login",
            Some(CONSOLE),
            &[(PLAIN, &replaced)],
            credentials(email),
        )
        .await?;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            f.state(&replaced).await?,
            (false, Some("signed_out".into())),
            "{email}"
        );
        assert!(
            f.live(&elsewhere).await?,
            "{email}: another sign-in of the person ended"
        );
        assert!(
            f.live(&answer.armed(PLAIN)?).await?,
            "{email}: the new sign-in ended"
        );
    }
    Ok(())
}

#[tokio::test]
async fn session_9_a_request_that_replaces_no_cookie_ends_nothing() -> TestResult {
    let f = fixture().await?;
    let app = f.app(shared()?);
    let held = f.sign_in(&f.ada).await?;
    let wrong = json!({ "email": f.ada, "password": "Wrong-passw0rd" });

    for (origin, body, expected) in [
        (Some(CONSOLE), wrong, StatusCode::UNAUTHORIZED),
        // The answer to these carries the token in its body, so the cookie stays.
        (None, credentials(&f.budi), StatusCode::OK),
        (Some(FOREIGN), credentials(&f.budi), StatusCode::OK),
    ] {
        let answer = post(&app, "/login", origin, &[(PLAIN, &held)], body).await?;
        assert_eq!(answer.status, expected, "{origin:?}: {}", answer.body);
        assert!(answer.cookies.is_empty(), "{origin:?}");
        assert!(
            f.live(&held).await?,
            "{origin:?} ended the sign-in of the cookie"
        );
    }
    Ok(())
}

/// Somebody else may have refreshed a stolen cookie, or another tab the person's
/// own: the token is spent, and the sign-in it belongs to is still open.
#[tokio::test]
async fn session_9_a_spent_cookie_ends_its_sign_in_too() -> TestResult {
    let f = fixture().await?;
    let app = f.app(shared()?);
    for spent_ago in ["0 seconds", "1 hour"] {
        let spent = f.sign_in(&f.ada).await?;
        let elsewhere = f.sign_in(&f.ada).await?;
        let successor = f.module.auth_service.refresh_token(&spent).await?;
        sqlx::query(
            "UPDATE sapiens.sessions SET revoked_at = revoked_at - $2::interval WHERE token_hash = $1",
        )
        .bind(crypto::hash_token(&spent))
        .bind(spent_ago)
        .execute(f.pool())
        .await?;

        let cookie = [(PLAIN, spent.as_str())];
        let answer = post(&app, "/login", Some(CONSOLE), &cookie, credentials(&f.budi)).await?;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            f.state(&successor.refresh_token).await?,
            (false, Some("signed_out".into())),
            "spent {spent_ago} ago"
        );
        assert!(
            f.live(&elsewhere).await?,
            "another sign-in of the person ended"
        );
    }
    Ok(())
}

#[tokio::test]
async fn session_9_the_answer_gives_no_hint_about_the_old_cookie() -> TestResult {
    let f = fixture().await?;
    let app = f.app(shared()?);
    let live = f.sign_in(&f.ada).await?;
    let spent = f.sign_in(&f.ada).await?;
    f.module.auth_service.refresh_token(&spent).await?;
    let ran_out = f.sign_in(&f.ada).await?;
    sqlx::query(
        "UPDATE sapiens.sessions SET expires_at = NOW() - INTERVAL '1 day' WHERE token_hash = $1",
    )
    .bind(crypto::hash_token(&ran_out))
    .execute(f.pool())
    .await?;

    for old in [
        live.as_str(),
        spent.as_str(),
        ran_out.as_str(),
        "no-such-token",
        "",
    ] {
        let cookie = [(PLAIN, old)];
        let answer = post(&app, "/login", Some(CONSOLE), &cookie, credentials(&f.budi)).await?;
        assert_eq!(answer.status, StatusCode::OK, "{old}: {}", answer.body);
        let fields: Vec<_> = answer.body.as_object().ok_or("an object")?.keys().collect();
        assert_eq!(fields, ["access_token", "expires_in"], "{old}");
        assert_eq!(answer.cookies.len(), 1, "{old}");
    }
    Ok(())
}

#[tokio::test]
async fn session_9_a_held_sign_in_replaces_the_cookie_at_its_second_step() -> TestResult {
    let f = fixture().await?;
    let app = f.app(shared()?);
    let held = f.sign_in(&f.ada).await?;
    let budi: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&f.budi)
        .fetch_one(f.pool())
        .await?;
    let (mfa, client) = (&f.module.mfa_service, ClientInfo::unknown());
    let secret = mfa.start_enrolment(budi, None, &client).await?.secret;
    let codes = mfa
        .confirm_enrolment(budi, &current_code(&secret)?, &client)
        .await?;
    let backup = codes.first().ok_or("backup codes")?.as_str().to_string();
    let cookie = [(PLAIN, held.as_str())];

    let first = post(&app, "/login", Some(CONSOLE), &cookie, credentials(&f.budi)).await?;
    let mfa_token = first.body.get("mfa_token").ok_or("a challenge")?;
    let refused = json!({ "mfa_token": mfa_token, "backup_code": "AAAAA-AAAAA" });
    let refused = post(&app, "/login/mfa", Some(CONSOLE), &cookie, refused).await?;
    assert_ne!(refused.status, StatusCode::OK);
    assert!(
        f.live(&held).await?,
        "a sign-in that is not complete ended the older one"
    );

    let proof = json!({ "mfa_token": mfa_token, "backup_code": backup });
    let second = post(&app, "/login/mfa", Some(CONSOLE), &cookie, proof).await?;

    assert_eq!(second.status, StatusCode::OK, "{}", second.body);
    assert!(
        !f.live(&held).await?,
        "the older sign-in outlived its cookie"
    );
    assert!(f.live(&second.armed(PLAIN)?).await?);
    Ok(())
}

#[tokio::test]
async fn session_9_a_sign_in_completed_by_enrolment_replaces_the_cookie_too() -> TestResult {
    let f = fixture_with(Arc::new(EnrolmentRequired)).await?;
    let app = f.app(shared()?);
    // Opened as if before the policy: nobody signs in without a second step now.
    let held = "an-older-refresh-token";
    SessionRepository::new(f.pool().clone())
        .create_auth_session(
            sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
                .bind(&f.ada)
                .fetch_one(f.pool())
                .await?,
            &crypto::hash_token(held),
            chrono::Utc::now() + chrono::Duration::days(1),
            false,
            &json!({}),
        )
        .await?;
    let cookie = [(PLAIN, held)];
    let first = post(&app, "/login", Some(CONSOLE), &cookie, credentials(&f.budi)).await?;
    let mfa_token = first.body.get("mfa_token").ok_or("a challenge")?;
    let start = json!({ "mfa_token": mfa_token });
    let start = post(&app, "/login/mfa/enrolment", Some(CONSOLE), &cookie, start).await?;
    assert!(
        f.live(held).await?,
        "a sign-in that is not complete ended the older one"
    );
    let secret = start
        .body
        .get("secret")
        .and_then(Value::as_str)
        .ok_or("a secret")?;

    let proof = json!({ "mfa_token": mfa_token, "code": current_code(secret)? });
    let done = post(
        &app,
        "/login/mfa/enrolment/confirm",
        Some(CONSOLE),
        &cookie,
        proof,
    )
    .await?;

    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    assert!(
        !f.live(held).await?,
        "the older sign-in outlived its cookie"
    );
    Ok(())
}

fn current_code(secret: &str) -> Result<String, BoxError> {
    let now = u64::try_from(chrono::Utc::now().timestamp())?;
    let seed = TotpSeed::from_base32(secret).map_err(|_| "the secret is base32")?;
    Ok(seed.code_at_step(step_at(now)).as_digits())
}

/// Each browser holds the other person's sign-in, so each new sign-in locks one
/// account to open and the other to end.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn session_9_two_people_swapping_browsers_do_not_block_each_other() -> TestResult {
    let f = fixture().await?;
    let app = f.app(shared()?);
    for round in 0..15 {
        let (of_ada, of_budi) = (f.sign_in(&f.ada).await?, f.sign_in(&f.budi).await?);
        // The address has its own limit; the test is not about it.
        sqlx::query("DELETE FROM sapiens.auth_throttle_buckets")
            .execute(f.pool())
            .await?;
        let (ada_cookie, budi_cookie) = ([(PLAIN, of_ada.as_str())], [(PLAIN, of_budi.as_str())]);
        let both = async {
            tokio::join!(
                post(
                    &app,
                    "/login",
                    Some(CONSOLE),
                    &ada_cookie,
                    credentials(&f.budi)
                ),
                post(
                    &app,
                    "/login",
                    Some(CONSOLE),
                    &budi_cookie,
                    credentials(&f.ada)
                ),
            )
        };
        let (one, two) = tokio::time::timeout(Duration::from_secs(8), both).await?;

        assert_eq!(
            (one?.status, two?.status),
            (StatusCode::OK, StatusCode::OK),
            "round {round}"
        );
        assert!(
            !f.live(&of_ada).await? && !f.live(&of_budi).await?,
            "round {round}"
        );
        assert_eq!(f.live_rows().await?, 2 * (round + 1), "round {round}");
    }
    Ok(())
}

// ── SESSION-10: every app has its own cookie ────────────────────────────────

#[tokio::test]
async fn session_10_an_app_signs_in_refreshes_and_signs_out_with_its_own_cookie() -> TestResult {
    let f = fixture().await?;
    for (cookies, console_name) in [
        (seller_named()?, PLAIN),
        (both_named()?, "sapiens_refresh_console"),
    ] {
        let app = f.app(cookies);
        let console = post(&app, "/login", Some(CONSOLE), &[], credentials(&f.ada)).await?;
        let console = console.armed(console_name)?;

        let jar = [(console_name, console.as_str())];
        let seller = post(&app, "/login", Some(SELLER), &jar, credentials(&f.budi)).await?;
        assert!(
            f.live(&console).await?,
            "signing in to one app ended the other's sign-in"
        );
        assert_eq!(seller.cookies.len(), 1);
        assert!(seller.cookies.iter().all(|(_, _, raw)| {
            ["Path=/auth;", "HttpOnly", "Secure", "SameSite=Strict"]
                .iter()
                .all(|a| raw.contains(a))
        }));
        let seller = seller.armed("sapiens_refresh_seller")?;

        let jar = [
            (console_name, console.as_str()),
            ("sapiens_refresh_seller", seller.as_str()),
        ];
        let refreshed = post(&app, "/refresh", Some(SELLER), &jar, Value::Null).await?;
        assert_eq!(refreshed.status, StatusCode::OK, "{}", refreshed.body);
        let next = refreshed.armed("sapiens_refresh_seller")?;
        assert!(f.live(&next).await? && f.live(&console).await?);

        let jar = [
            (console_name, console.as_str()),
            ("sapiens_refresh_seller", next.as_str()),
        ];
        let out = post(
            &app,
            "/logout",
            Some(SELLER),
            &jar,
            json!({ "scope": "session" }),
        )
        .await?;
        assert_eq!(out.status, StatusCode::OK);
        assert_eq!(out.cleared(), ["sapiens_refresh_seller"]);
        assert!(!f.live(&next).await?);
        assert!(
            f.live(&console).await?,
            "signing out of one app ended the other's sign-in"
        );
    }
    Ok(())
}

#[tokio::test]
async fn session_10_only_the_listed_origin_chooses_the_cookie() -> TestResult {
    let f = fixture().await?;
    let app = f.app(both_named()?);
    let token = f.sign_in(&f.ada).await?;
    let jar = [("sapiens_refresh_seller", token.as_str())];

    for origin in [
        None,
        Some(FOREIGN),
        Some("null"),
        Some("https://seller.example.org.evil.net"),
    ] {
        let answer = post(&app, "/refresh", origin, &jar, Value::Null).await?;
        assert!(
            matches!(
                answer.status,
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ),
            "{origin:?} answered {}",
            answer.status
        );
        post(&app, "/logout", origin, &jar, Value::Null).await?;
        assert!(
            f.live(&token).await?,
            "{origin:?} reached the seller's cookie"
        );
    }
    let other = post(&app, "/refresh", Some(CONSOLE), &jar, Value::Null).await?;
    assert_eq!(
        other.status,
        StatusCode::UNAUTHORIZED,
        "the console refreshed the seller's cookie"
    );
    assert!(f.live(&token).await?);
    Ok(())
}

#[tokio::test]
async fn session_10_a_sign_in_from_before_the_names_goes_on_in_the_first_app() -> TestResult {
    let f = fixture().await?;
    let app = f.app(both_named()?);
    let tokens = f
        .module
        .auth_service
        .login(&f.ada, PASSWORD, true, &ClientInfo::unknown())
        .await?
        .tokens()
        .ok_or("no second step here")?;
    let old = [(PLAIN, tokens.refresh_token.as_str())];

    let seller = post(&app, "/refresh", Some(SELLER), &old, Value::Null).await?;

    assert_eq!(seller.status, StatusCode::OK, "{}", seller.body);
    assert!(f.live(&seller.armed("sapiens_refresh_seller")?).await?);
    assert_eq!(
        seller.cleared(),
        [PLAIN],
        "the spent cookie stayed for the other app to replay"
    );
    let kept = seller
        .cookies
        .iter()
        .any(|(_, v, raw)| !v.is_empty() && raw.contains("Max-Age=2592000"));
    assert!(
        kept,
        "the remembered sign-in lost its lifetime: {:?}",
        seller.cookies
    );
    Ok(())
}

/// While an app still uses the default name, that cookie is that app's.
#[tokio::test]
async fn session_10_a_default_cookie_in_use_is_no_other_apps() -> TestResult {
    let f = fixture().await?;
    let app = f.app(seller_named()?);
    let console = f.sign_in(&f.ada).await?;
    let jar = [(PLAIN, console.as_str())];

    let refresh = post(&app, "/refresh", Some(SELLER), &jar, Value::Null).await?;
    let out = post(&app, "/logout", Some(SELLER), &jar, Value::Null).await?;

    assert_eq!(refresh.status, StatusCode::UNAUTHORIZED);
    assert_eq!(out.cleared(), ["sapiens_refresh_seller"]);
    assert!(
        f.live(&console).await?,
        "the seller app used the console's cookie"
    );
    Ok(())
}

/// A sign-in replaces only its own app's cookie, so an older cookie may still be
/// there; a sign-out that left it would be undone by the next refresh.
#[tokio::test]
async fn session_10_a_sign_out_leaves_no_older_cookie_to_come_back_with() -> TestResult {
    let f = fixture().await?;
    let app = f.app(both_named()?);
    let old = f.sign_in(&f.ada).await?;
    let new = post(
        &app,
        "/login",
        Some(SELLER),
        &[(PLAIN, &old)],
        credentials(&f.ada),
    )
    .await?;
    let new = new.armed("sapiens_refresh_seller")?;
    assert!(
        f.live(&old).await?,
        "a sign-in looked at a cookie that is not its app's"
    );

    let jar = [
        ("sapiens_refresh_seller", new.as_str()),
        (PLAIN, old.as_str()),
    ];
    let out = post(
        &app,
        "/logout",
        Some(SELLER),
        &jar,
        json!({ "scope": "session" }),
    )
    .await?;

    assert_eq!(out.cleared(), ["sapiens_refresh_seller", PLAIN]);
    assert_eq!(f.live_rows().await?, 0);
    Ok(())
}

/// The older cookie may be another person's: the scope is not about them.
#[tokio::test]
async fn session_10_a_sign_out_everywhere_reaches_only_the_account_of_the_apps_cookie() -> TestResult
{
    let f = fixture().await?;
    let app = f.app(both_named()?);
    for body in [Value::Null, json!({ "scope": "all" })] {
        let old_of_budi = f.sign_in(&f.budi).await?;
        let budi_elsewhere = f.sign_in(&f.budi).await?;
        let of_ada = f.sign_in(&f.ada).await?;
        let ada_elsewhere = f.sign_in(&f.ada).await?;
        let jar = [
            ("sapiens_refresh_console", of_ada.as_str()),
            (PLAIN, old_of_budi.as_str()),
        ];

        let out = post(&app, "/logout", Some(CONSOLE), &jar, body.clone()).await?;

        assert_eq!(out.status, StatusCode::OK, "{}", out.body);
        assert_eq!(out.cleared(), ["sapiens_refresh_console", PLAIN]);
        assert!(
            !f.live(&of_ada).await? && !f.live(&ada_elsewhere).await?,
            "{body}"
        );
        assert!(
            !f.live(&old_of_budi).await?,
            "{body}: the older cookie can come back"
        );
        assert!(
            f.live(&budi_elsewhere).await?,
            "{body} signed the other person out everywhere"
        );
    }
    Ok(())
}

#[tokio::test]
async fn session_10_an_older_cookie_on_its_own_gets_the_scope_asked_for() -> TestResult {
    let f = fixture().await?;
    let app = f.app(both_named()?);
    let old = f.sign_in(&f.ada).await?;
    let elsewhere = f.sign_in(&f.ada).await?;

    let out = post(
        &app,
        "/logout",
        Some(CONSOLE),
        &[(PLAIN, &old)],
        Value::Null,
    )
    .await?;

    assert_eq!(out.status, StatusCode::OK);
    assert!(!f.live(&old).await? && !f.live(&elsewhere).await?);
    Ok(())
}

/// An empty app cookie must not hide the older one, which would then be left.
#[tokio::test]
async fn session_10_an_empty_cookie_is_no_cookie() -> TestResult {
    let f = fixture().await?;
    let app = f.app(both_named()?);
    let old = f.sign_in(&f.ada).await?;
    let jar = [("sapiens_refresh_seller", ""), (PLAIN, old.as_str())];

    let refreshed = post(&app, "/refresh", Some(SELLER), &jar, Value::Null).await?;

    assert_eq!(refreshed.status, StatusCode::OK, "{}", refreshed.body);
    assert_eq!(refreshed.cleared(), [PLAIN]);
    Ok(())
}

// ── SESSION-13: the host may refuse a refresh ───────────────────────────────

/// Notes the token of every refresh, and refuses as told.
struct HostLimit {
    seen: Mutex<Vec<String>>,
    refuse: Option<fn(axum::response::Response) -> RefreshRefusal>,
}

#[async_trait::async_trait]
impl RefreshCheck for HostLimit {
    async fn check(&self, attempt: RefreshAttempt<'_>) -> Result<(), RefreshRefusal> {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(attempt.token.to_string());
        }
        let Some(refusal) = self.refuse else {
            return Ok(());
        };
        let answer = (StatusCode::UNAUTHORIZED, "the host's limit").into_response();
        Err(refusal(answer))
    }
}

fn limited(
    f: &Fixture,
    refuse: Option<fn(axum::response::Response) -> RefreshRefusal>,
) -> Result<(Router, Arc<HostLimit>), BoxError> {
    let limit = Arc::new(HostLimit {
        seen: Mutex::default(),
        refuse,
    });
    let state = f
        .auth_state(both_named()?)
        .with_refresh_check(limit.clone());
    Ok((create_public_auth_routes(state), limit))
}

/// Wherever the token comes from, the host sees the one that is spent.
#[tokio::test]
async fn session_13_the_host_is_asked_about_the_token_that_is_spent() -> TestResult {
    let f = fixture().await?;
    let (app, limit) = limited(&f, None)?;
    let decoy = f.sign_in(&f.budi).await?;
    let mut spent = Vec::new();
    for (jar_name, in_body) in [
        (Some("sapiens_refresh_console"), false),
        (Some(PLAIN), false),
        (None, true),
    ] {
        let token = f.sign_in(&f.ada).await?;
        let mut jar = vec![("sapiens_refresh_seller", decoy.as_str())];
        jar.extend(jar_name.map(|name| (name, token.as_str())));
        let body = if in_body {
            json!({ "refresh_token": token })
        } else {
            Value::Null
        };

        let answer = post(&app, "/refresh", Some(CONSOLE), &jar, body).await?;

        assert_eq!(
            answer.status,
            StatusCode::OK,
            "{jar_name:?}: {}",
            answer.body
        );
        assert!(
            !f.live(&token).await?,
            "{jar_name:?} was not the token spent"
        );
        spent.push(token);
    }
    assert_eq!(*limit.seen.lock().map_err(|e| e.to_string())?, spent);
    Ok(())
}

#[tokio::test]
async fn session_13_a_refused_refresh_spends_nothing_and_clears_only_a_cookie_that_is_over(
) -> TestResult {
    let f = fixture().await?;
    let (over, _) = limited(&f, Some(RefreshRefusal::SignedOut))?;
    let (later, _) = limited(&f, Some(RefreshRefusal::TryAgain))?;
    let token = f.sign_in(&f.ada).await?;
    let body = json!({ "refresh_token": token });
    let own = "sapiens_refresh_console";

    for (app, name, body, cleared) in [
        (&over, own, Value::Null, vec![own]),
        (&over, PLAIN, Value::Null, vec![own, PLAIN]),
        // The token of the body is not the cookie's.
        (&over, own, body, vec![]),
        (&later, own, Value::Null, vec![]),
    ] {
        let answer = post(app, "/refresh", Some(CONSOLE), &[(name, &token)], body).await?;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        assert_eq!(answer.cleared(), cleared, "{name}");
        assert_eq!(answer.cookies.len(), cleared.len(), "{name}");
        assert!(f.live(&token).await?, "a refused refresh spent the token");
    }
    Ok(())
}
