//! The refresh cookie of a browser, on a real Postgres (`DATABASE_URL` names the
//! server): one cookie per app.

use std::sync::{Arc, Once};

use axum::body::Body;
use axum::http::{header, HeaderValue, Request, StatusCode};
use axum::Router;
use backbone_sapiens::application::service::ClientInfo;
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::infrastructure::auth::refresh_cookie::RefreshCookies;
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

/// The console keeps the default name; the seller app has its own.
fn seller_named() -> Result<RefreshCookies, BoxError> {
    Ok(RefreshCookies::new("/auth".into(), vec![CONSOLE.into()])
        .with_app("seller", vec![SELLER.into()])?)
}

fn both_named() -> Result<RefreshCookies, BoxError> {
    Ok(RefreshCookies::new("/auth".into(), vec![])
        .with_app("console", vec![CONSOLE.into()])?
        .with_app("seller", vec![SELLER.into()])?)
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    fn app(&self, cookies: RefreshCookies) -> Router {
        let m = &self.module;
        create_public_auth_routes(
            PublicAuthState::new(
                m.auth_service.clone(),
                m.signup_policy_service.clone(),
                m.auth_throttle_service.clone(),
                m.device_trust_key_service.clone(),
            )
            .with_refresh_cookies(cookies),
        )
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

async fn fixture() -> Result<Fixture, BoxError> {
    static KEY: Once = Once::new();
    KEY.call_once(|| {
        std::env::set_var("CREDENTIAL_MASTER_KEY", "0123456789abcdef0123456789abcdef");
    });
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = Arc::new(
        SapiensModule::builder()
            .with_database(db.pool().clone())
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
