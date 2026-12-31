//! `POST /logout` and which sign-ins it ends, on a real Postgres
//! (`DATABASE_URL` names the server).
//!
//! A sign-in is one rotation family: the login and every refresh of it. With
//! `"scope": "session"` logout ends that family and nothing else; without a
//! scope, or with `"scope": "all"`, it ends every sign-in of the account. The
//! sign-in is named by a refresh token or, without one, by the access token.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use backbone_sapiens::application::service::{ClientInfo, RegisterInput};
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::infrastructure::auth::jwt::{JwtConfig, JwtService};
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

const PASSWORD: &str = "Passw0rd-long";
const ORIGIN: &str = "http://127.0.0.1:3000";

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

struct Fixture {
    db: TestDatabase,
    module: SapiensModule,
    email: String,
}

/// What `/logout` answered.
struct Answer {
    status: StatusCode,
    body: String,
    set_cookie: Option<String>,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    fn router(&self) -> Router {
        let m = &self.module;
        create_public_auth_routes(
            PublicAuthState::new(
                m.auth_service.clone(),
                m.signup_policy_service.clone(),
                m.auth_throttle_service.clone(),
                m.device_trust_key_service.clone(),
            )
            .with_cookie_mode(vec![ORIGIN.to_string()], "/api/v1/auth".to_string()),
        )
    }

    /// Sign in once more; answers the new sign-in's refresh token.
    async fn sign_in(&self) -> Result<String, BoxError> {
        let tokens = self
            .module
            .auth_service
            .login(&self.email, PASSWORD, false, &ClientInfo::unknown())
            .await?
            .tokens()
            .ok_or("the user has no second step")?;
        Ok(tokens.refresh_token)
    }

    async fn sign_in_both_tokens(&self) -> Result<(String, String), BoxError> {
        let auth = &self.module.auth_service;
        let outcome = auth
            .login(&self.email, PASSWORD, false, &ClientInfo::unknown())
            .await?;
        let tokens = outcome.tokens().ok_or("the user has no second step")?;
        Ok((tokens.access_token, tokens.refresh_token))
    }

    async fn rotate(&self, token: &str) -> Result<String, BoxError> {
        Ok(self
            .module
            .auth_service
            .refresh_token(token)
            .await?
            .refresh_token)
    }

    /// Whether the row this token names is still live. Read from the table, so
    /// that asking never trips the replay response of `/refresh`.
    async fn is_live(&self, token: &str) -> Result<bool, BoxError> {
        Ok(sqlx::query_scalar(
            "SELECT revoked_at IS NULL FROM sapiens.sessions WHERE token_hash = $1",
        )
        .bind(crypto::hash_token(token))
        .fetch_one(self.pool())
        .await?)
    }

    async fn live_sessions(&self) -> Result<i64, BoxError> {
        Ok(
            sqlx::query_scalar("SELECT COUNT(*) FROM sapiens.sessions WHERE revoked_at IS NULL")
                .fetch_one(self.pool())
                .await?,
        )
    }

    /// Sign out with an access token alone.
    async fn logout_as(&self, access: &str, scope: Option<&str>) -> Result<Answer, BoxError> {
        let body = scope.map_or_else(String::new, |scope| json!({ "scope": scope }).to_string());
        let request = Request::builder()
            .method("POST")
            .uri("/logout")
            .header(header::AUTHORIZATION, format!("Bearer {access}"));
        self.send(request.body(Body::from(body))?).await
    }

    async fn logout(&self, body: String, cookie: Option<&str>) -> Result<Answer, BoxError> {
        let mut request = Request::builder()
            .method("POST")
            .uri("/logout")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(token) = cookie {
            request = request
                .header(header::ORIGIN, ORIGIN)
                .header(header::COOKIE, format!("sapiens_refresh={token}"));
        }
        self.send(request.body(Body::from(body))?).await
    }

    async fn send(&self, request: Request<Body>) -> Result<Answer, BoxError> {
        let response = self.router().oneshot(request).await?;
        let status = response.status();
        let set_cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await?;
        Ok(Answer {
            status,
            body: String::from_utf8(bytes.to_vec())?,
            set_cookie,
        })
    }
}

/// One verified, active account that has not signed in yet.
async fn fixture() -> Result<Fixture, BoxError> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    let email = format!("logout-{}@example.org", Uuid::new_v4().simple());
    module
        .auth_service
        .register(RegisterInput {
            email: email.clone(),
            password: PASSWORD.into(),
            confirm_password: PASSWORD.into(),
            first_name: None,
            last_name: None,
            accept_terms: true,
            username: None,
        })
        .await?;
    sqlx::query("UPDATE users SET email_verified = TRUE, status = 'active' WHERE email = $1")
        .bind(&email)
        .execute(db.pool())
        .await?;
    Ok(Fixture { db, module, email })
}

fn request(token: &str, scope: Option<Value>) -> String {
    let mut body = json!({ "refresh_token": token });
    if let (Some(scope), Some(object)) = (scope, body.as_object_mut()) {
        object.insert("scope".into(), scope);
    }
    body.to_string()
}

#[tokio::test]
async fn session_scope_ends_the_rotated_family_and_no_other_sign_in() -> TestResult {
    let f = fixture().await?;
    let first = f.sign_in().await?;
    let current = f.rotate(&first).await?;
    let other = f.sign_in().await?;

    let answer = f
        .logout(request(&current, Some(json!("session"))), None)
        .await?;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        !f.is_live(&current).await?,
        "the current token survived logout"
    );
    assert!(f.is_live(&other).await?, "another sign-in was ended");
    assert_eq!(f.live_sessions().await?, 1);
    assert!(
        f.rotate(&current).await.is_err(),
        "the logged-out token still refreshes"
    );
    assert!(
        f.rotate(&first).await.is_err(),
        "the older token still refreshes"
    );
    f.rotate(&other).await?;
    Ok(())
}

#[tokio::test]
async fn session_scope_with_an_already_rotated_token_ends_its_successor() -> TestResult {
    let f = fixture().await?;
    let first = f.sign_in().await?;
    let current = f.rotate(&first).await?;
    let other = f.sign_in().await?;

    let answer = f
        .logout(request(&first, Some(json!("session"))), None)
        .await?;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        !f.is_live(&current).await?,
        "the newer token of the sign-in survived"
    );
    assert!(f.is_live(&other).await?, "another sign-in was ended");
    Ok(())
}

#[tokio::test]
async fn no_scope_and_all_end_every_sign_in() -> TestResult {
    let f = fixture().await?;
    for scope in [None, Some(json!("all"))] {
        let token = f.sign_in().await?;
        f.sign_in().await?;

        let answer = f.logout(request(&token, scope.clone()), None).await?;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            f.live_sessions().await?,
            0,
            "scope {scope:?} left a sign-in alive"
        );
    }
    Ok(())
}

#[tokio::test]
async fn unknown_spent_and_expired_tokens_answer_like_a_live_one() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;
    f.sign_in().await?;
    let session = || Some(json!("session"));

    let live = f.logout(request(&token, session()), None).await?;
    let spent = f.logout(request(&token, session()), None).await?;
    let unknown = f.logout(request("no-such-token", session()), None).await?;
    let expired = f.sign_in().await?;
    sqlx::query(
        "UPDATE sapiens.sessions SET expires_at = NOW() - INTERVAL '1 day' WHERE token_hash = $1",
    )
    .bind(crypto::hash_token(&expired))
    .execute(f.pool())
    .await?;
    let expired = f.logout(request(&expired, session()), None).await?;

    for answer in [&spent, &unknown, &expired] {
        assert_eq!((answer.status, &answer.body), (live.status, &live.body));
    }
    assert_eq!(
        f.live_sessions().await?,
        1,
        "only the untouched sign-in is left"
    );
    Ok(())
}

#[tokio::test]
async fn a_scope_that_is_not_understood_is_refused_and_ends_nothing() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;
    f.sign_in().await?;

    for scope in [
        json!("device"),
        json!("Session"),
        json!(""),
        json!(true),
        json!(null),
    ] {
        let in_body = f.logout(request(&token, Some(scope.clone())), None).await?;
        let by_cookie = f
            .logout(json!({ "scope": scope }).to_string(), Some(&token))
            .await?;

        for answer in [in_body, by_cookie] {
            assert_eq!(
                answer.status,
                StatusCode::BAD_REQUEST,
                "scope {scope}: {}",
                answer.body
            );
            assert!(
                answer.set_cookie.is_none(),
                "a refused logout cleared the cookie"
            );
        }
        assert_eq!(f.live_sessions().await?, 2, "scope {scope} ended a sign-in");
    }
    Ok(())
}

#[tokio::test]
async fn cookie_mode_session_scope_clears_the_cookie_and_keeps_other_sign_ins() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;
    let other = f.sign_in().await?;

    let answer = f
        .logout(json!({ "scope": "session" }).to_string(), Some(&token))
        .await?;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let cookie = answer.set_cookie.ok_or("logout did not clear the cookie")?;
    assert!(cookie.contains("Max-Age=0"), "{cookie}");
    assert!(!f.is_live(&token).await?);
    assert!(f.is_live(&other).await?, "another sign-in was ended");
    Ok(())
}

/// The cookie is the only thing that can end the sign-in: a client that lost it
/// to a failed sign-out could not try again.
#[tokio::test]
async fn cookie_mode_keeps_the_cookie_when_the_sign_out_failed() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;
    sqlx::raw_sql(
        "CREATE FUNCTION public.refuse_ending() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'no ending today'; END $$; \
         CREATE TRIGGER refuse_ending BEFORE UPDATE ON sapiens.sessions \
         FOR EACH ROW EXECUTE FUNCTION public.refuse_ending();",
    )
    .execute(f.pool())
    .await?;

    for scope in ["session", "all"] {
        let body = json!({ "scope": scope }).to_string();
        let answer = f.logout(body, Some(&token)).await?;
        assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR, "{scope}");
        assert_eq!(answer.set_cookie, None, "{scope}");
    }
    assert!(f.is_live(&token).await?);
    Ok(())
}

/// SESSION-11: the access token names the sign-in, also after a refresh.
#[tokio::test]
async fn session_11_an_access_token_alone_ends_what_the_scope_says() -> TestResult {
    let f = fixture().await?;
    let (access, refresh) = f.sign_in_both_tokens().await?;
    let successor = f.rotate(&refresh).await?;
    let other = f.sign_in().await?;

    let answer = f.logout_as(&access, Some("session")).await?;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert!(
        !f.is_live(&successor).await?,
        "the sign-in of the access token is alive"
    );
    assert!(f.is_live(&other).await?, "another sign-in was ended");

    // Its sign-in is over, so it no longer speaks for the account.
    for scope in [None, Some("all"), Some("session")] {
        assert_eq!(f.logout_as(&access, scope).await?.status, StatusCode::OK);
        assert!(
            f.is_live(&other).await?,
            "{scope:?}: an old access token ended a sign-in"
        );
    }

    for scope in [None, Some("all")] {
        let (access, _) = f.sign_in_both_tokens().await?;
        assert_eq!(f.logout_as(&access, scope).await?.status, StatusCode::OK);
        assert_eq!(
            f.live_sessions().await?,
            0,
            "{scope:?} left a sign-in alive"
        );
    }
    Ok(())
}

/// Signed with the module's own key, which without a configured one is the
/// development default.
#[tokio::test]
async fn session_11_an_access_token_that_names_no_sign_in_ends_nothing_and_says_so() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;
    let user: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&f.email)
        .fetch_one(f.pool())
        .await?;
    let jwt = JwtService::new(JwtConfig::from_env());
    let (nameless, _) = jwt.generate_access_token(&user.to_string(), &f.email, &[])?;
    let family: Uuid = sqlx::query_scalar("SELECT family_id FROM sapiens.sessions")
        .fetch_one(f.pool())
        .await?;
    let stranger = Uuid::new_v4().to_string();
    let (not_the_owner, _) = jwt.generate_session_access_token(&stranger, &f.email, &[], family)?;

    for scope in [None, Some("all"), Some("session")] {
        let answer = f.logout_as(&nameless, scope).await?;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
        assert!(answer.body.contains("SIGN_IN_NOT_NAMED"), "{}", answer.body);
        assert_eq!(answer.set_cookie, None);
        for useless in ["not-a-token", not_the_owner.as_str()] {
            assert_eq!(f.logout_as(useless, scope).await?.status, StatusCode::OK);
        }
        assert!(
            f.is_live(&token).await?,
            "{scope:?} ended a sign-in the token does not name"
        );
    }
    Ok(())
}
