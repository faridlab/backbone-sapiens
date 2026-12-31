//! Refresh-token rotation on a real Postgres (`DATABASE_URL` names the server):
//! the retry of a lost answer, the replay, the recorded reason and the `sid`
//! claim. What happens when an ending runs at the same time is in
//! `session_races_live.rs`.
//!
//! - SESSION-3: within the grace, a spent token whose successor nobody used is
//!   answered with a new token that replaces that successor.
//! - SESSION-4: any other spent token ends its sign-in, and a failure to end it
//!   is an error, not a refusal.
//! - SESSION-5: every ended row says why.
//! - SESSION-6: every access token names its sign-in, the same across refreshes.
//! - SESSION-7: a token spent longer ago than the grace signs out its own sign-in only.
//! - SESSION-8: a generic update ends, revives and prolongs no session.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use backbone_sapiens::application::service::{AuthError, AuthService, ClientInfo, LoginResult};
use backbone_sapiens::domain::entity::SessionEndReason;
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::infrastructure::auth::jwt::{JwtConfig, JwtService};
use backbone_sapiens::infrastructure::persistence::SessionRepository;
use backbone_sapiens::presentation::http::session_handler::create_session_transition_routes;
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use chrono::Duration;
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

const PASSWORD: &str = "Passw0rd-long";

struct Fixture {
    db: TestDatabase,
    module: SapiensModule,
    user: Uuid,
    email: String,
}

/// A session row as the assertions read it: live, reason, id, successor.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
struct Row {
    id: Uuid,
    family_id: Uuid,
    live: bool,
    end_reason: Option<String>,
    replaced_by: Option<Uuid>,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    fn auth(&self) -> &AuthService {
        &self.module.auth_service
    }

    async fn sign_in(&self) -> Result<LoginResult, BoxError> {
        Ok(self
            .auth()
            .login(&self.email, PASSWORD, false, &ClientInfo::unknown())
            .await?
            .tokens()
            .ok_or("the user has no second step")?)
    }

    async fn refresh(&self, token: &str) -> Result<LoginResult, AuthError> {
        self.auth().refresh_token(token).await
    }

    async fn row(&self, token: &str) -> Result<Row, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, family_id, revoked_at IS NULL AS live, end_reason::text, replaced_by \
             FROM sapiens.sessions WHERE token_hash = $1",
        )
        .bind(crypto::hash_token(token))
        .fetch_one(self.pool())
        .await
    }

    async fn reason(&self, token: &str) -> Result<Option<String>, sqlx::Error> {
        Ok(self.row(token).await?.end_reason)
    }

    async fn live_rows(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM sapiens.sessions WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(self.user)
        .fetch_one(self.pool())
        .await
    }

    /// Move the moment a token was spent into the past.
    async fn spent_earlier(&self, token: &str, seconds: f64) -> TestResult {
        sqlx::query(
            "UPDATE sapiens.sessions SET revoked_at = revoked_at - make_interval(secs => $2) \
             WHERE token_hash = $1",
        )
        .bind(crypto::hash_token(token))
        .bind(seconds)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    async fn set(&self, token: &str, assignment: &str) -> TestResult {
        sqlx::query(&format!(
            "UPDATE sapiens.sessions SET {assignment} WHERE token_hash = $1"
        ))
        .bind(crypto::hash_token(token))
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

async fn fixture_with(grace: Option<Duration>) -> Result<Fixture, BoxError> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let mut builder = SapiensModule::builder().with_database(db.pool().clone());
    if let Some(grace) = grace {
        builder = builder.with_refresh_retry_grace(grace);
    }
    let module = builder.build()?;
    let tag = Uuid::new_v4().simple().to_string();
    let email = format!("rotate-{tag}@example.org");
    let user = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("rot{}", tag.get(..12).ok_or("a short tag")?))
    .bind(&email)
    .bind(crypto::hash_password(PASSWORD)?)
    .fetch_one(db.pool())
    .await?;
    Ok(Fixture {
        db,
        module,
        user,
        email,
    })
}

async fn fixture() -> Result<Fixture, BoxError> {
    fixture_with(None).await
}

fn refused(answer: &Result<LoginResult, AuthError>) -> bool {
    matches!(answer, Err(AuthError::Validation(_)))
}

// ── SESSION-3: the retry ────────────────────────────────────────────────────

#[tokio::test]
async fn session_3_a_retry_within_the_grace_replaces_the_answer_that_was_lost() -> TestResult {
    let f = fixture().await?;
    let first = f.sign_in().await?.refresh_token;
    let lost = f.refresh(&first).await?.refresh_token;

    // Two retries: the second one must find the row the first one left live.
    let again = f.refresh(&first).await?.refresh_token;
    let kept = f.refresh(&first).await?.refresh_token;

    assert_eq!(
        f.live_rows().await?,
        1,
        "the sign-in has several live lines"
    );
    let live = f.row(&kept).await?;
    assert!(live.live);
    for spent in [&first, &lost, &again] {
        let row = f.row(spent).await?;
        assert_eq!(row.end_reason.as_deref(), Some("rotated"));
        assert_eq!(
            (row.live, row.replaced_by, row.family_id),
            (false, Some(live.id), live.family_id)
        );
    }
    // A client left with one of the replaced answers finds its way too.
    f.refresh(&lost).await?;
    assert_eq!(f.live_rows().await?, 1);
    Ok(())
}

#[tokio::test]
async fn session_3_the_grace_ends_and_is_the_hosts_to_set() -> TestResult {
    // (the host's setting, how long ago the token was spent, is it answered)
    let cases = [
        (None, 29.0, true),
        (None, 31.0, false),
        (Some(Duration::seconds(5)), 4.0, true),
        (Some(Duration::seconds(5)), 6.0, false),
        (Some(Duration::zero()), 0.0, false),
        (Some(Duration::hours(1)), 59.0, true),
        (Some(Duration::hours(1)), 61.0, false),
    ];
    for (grace, age, answered) in cases {
        let f = fixture_with(grace).await?;
        let first = f.sign_in().await?.refresh_token;
        f.refresh(&first).await?;
        f.spent_earlier(&first, age).await?;

        let answer = f.refresh(&first).await;

        assert_eq!(
            answer.is_ok(),
            answered,
            "grace {grace:?}, spent {age}s ago"
        );
        assert_eq!(f.live_rows().await?, i64::from(answered));
    }
    Ok(())
}

#[tokio::test]
async fn session_3_a_used_successor_ends_the_grace_at_once() -> TestResult {
    let f = fixture().await?;
    let first = f.sign_in().await?.refresh_token;
    let second = f.refresh(&first).await?.refresh_token;
    let third = f.refresh(&second).await?.refresh_token;

    assert!(refused(&f.refresh(&first).await));

    assert_eq!(f.reason(&third).await?.as_deref(), Some("replayed"));
    assert_eq!(f.live_rows().await?, 0);
    Ok(())
}

#[tokio::test]
async fn session_3_a_thief_who_used_the_grace_is_ended_by_the_persons_next_refresh() -> TestResult {
    let f = fixture().await?;
    let stolen = f.sign_in().await?.refresh_token;
    let persons = f.refresh(&stolen).await?.refresh_token;
    let thiefs = f.refresh(&stolen).await?.refresh_token;
    f.spent_earlier(&persons, 3_600.0).await?;

    assert!(refused(&f.refresh(&persons).await));

    assert_eq!(f.reason(&thiefs).await?.as_deref(), Some("replayed"));
    assert_eq!(f.live_rows().await?, 0);
    Ok(())
}

#[tokio::test]
async fn session_3_a_password_change_leaves_no_retry_into_the_kept_sign_in() -> TestResult {
    let f = fixture().await?;
    let stolen = f.sign_in().await?.refresh_token;
    let kept = f.refresh(&stolen).await?.refresh_token;
    let keep = f.auth().session_id_for_refresh_token(f.user, &kept).await;
    assert!(keep.is_some());
    let new = "NewPassw0rd-2";
    f.auth()
        .change_password(f.user, &f.email, PASSWORD, new, new, keep)
        .await?;
    assert!(f.row(&kept).await?.live, "the kept sign-in was ended");

    assert!(refused(&f.refresh(&stolen).await));
    Ok(())
}

// ── SESSION-4: the replay ───────────────────────────────────────────────────

#[tokio::test]
async fn session_4_a_replay_that_cannot_end_the_sign_in_is_an_error() -> TestResult {
    let f = fixture_with(Some(Duration::zero())).await?;
    let first = f.sign_in().await?.refresh_token;
    f.refresh(&first).await?;
    sqlx::raw_sql(
        "CREATE FUNCTION public.no_ending() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'storage is broken'; END $$; \
         CREATE TRIGGER no_ending BEFORE UPDATE ON sapiens.sessions \
         FOR EACH ROW EXECUTE FUNCTION public.no_ending();",
    )
    .execute(f.pool())
    .await?;

    let answer = f.refresh(&first).await;

    assert!(
        matches!(answer, Err(AuthError::Internal(_))),
        "a failed revocation was answered as a plain refusal"
    );
    sqlx::raw_sql("DROP TRIGGER no_ending ON sapiens.sessions")
        .execute(f.pool())
        .await?;
    assert!(refused(&f.refresh(&first).await), "the next replay");
    assert_eq!(f.live_rows().await?, 0);
    Ok(())
}

// ── SESSION-2: rows and accounts that are gone ──────────────────────────────

/// The generic delete of a session row, and its generic revocation, end the
/// whole sign-in, also when the row was rotated away in the meantime.
#[tokio::test]
async fn session_2_deleting_or_revoking_a_session_row_ends_its_sign_in() -> TestResult {
    let f = fixture().await?;
    for act in ["delete", "revoke", "expire"] {
        let first = f.sign_in().await?.refresh_token;
        let id = f.row(&first).await?.id.to_string();
        let sessions = &f.module.session_service;
        if act == "delete" {
            sessions.soft_delete(&id).await?;
        } else {
            let router = create_session_transition_routes(sessions.clone());
            let request = Request::builder()
                .method("POST")
                .uri(format!("/sessions/{id}/transitions/{act}"))
                .body(Body::empty())?;
            assert_eq!(router.oneshot(request).await?.status(), StatusCode::OK);
        }

        let row = f.row(&first).await?;
        assert_eq!(
            (row.live, row.end_reason.as_deref()),
            (false, Some("ended_by_operator")),
            "{act}"
        );
        assert!(refused(&f.refresh(&first).await), "{act}");
        assert_eq!(f.live_rows().await?, 0, "{act}");
    }
    let spent = f.sign_in().await?.refresh_token;
    f.refresh(&spent).await?;
    let id = f.row(&spent).await?.id.to_string();
    f.module.session_service.soft_delete(&id).await?;
    assert_eq!(f.live_rows().await?, 0, "the successor outlived the delete");
    Ok(())
}

/// SESSION-12: `SessionRevokedEvent` says that an operator moved a session to
/// revoked, once for each. Every other ending is told by its row alone.
#[tokio::test]
async fn session_12_only_the_transitions_send_the_revoked_event() -> TestResult {
    let f = fixture().await?;
    let sessions = &f.module.session_service;
    let mut moved = Vec::new();
    for act in ["revoke", "expire"] {
        let id = f
            .row(&f.sign_in().await?.refresh_token)
            .await?
            .id
            .to_string();
        let request = Request::builder()
            .method("POST")
            .uri(format!("/sessions/{id}/transitions/{act}"))
            .body(Body::empty())?;
        let answer = create_session_transition_routes(sessions.clone())
            .oneshot(request)
            .await?;
        assert_eq!(answer.status(), StatusCode::OK, "{act}");
        moved.push(id);
    }
    let deleted = f
        .row(&f.sign_in().await?.refresh_token)
        .await?
        .id
        .to_string();
    sessions.soft_delete(&deleted).await?;
    f.auth()
        .logout_session(&f.sign_in().await?.refresh_token)
        .await?;
    f.sign_in().await?;
    f.auth().logout(f.user).await?;
    assert_eq!(f.live_rows().await?, 0);

    let told: Vec<String> = sqlx::query_scalar(
        "SELECT aggregate_id FROM sapiens.outbox_events \
         WHERE event_type = 'SessionRevokedEvent' ORDER BY occurred_at",
    )
    .fetch_all(f.pool())
    .await?;
    assert_eq!(told, moved);
    Ok(())
}

/// A generic update may not end a row, bring an ended one back or move its
/// expiry: it runs none of the steps that end a sign-in.
#[tokio::test]
async fn session_8_a_generic_update_neither_ends_nor_revives_a_session() -> TestResult {
    let f = fixture().await?;
    let sessions = &f.module.session_service;
    let live = f.sign_in().await?.refresh_token;
    let ended = f.sign_in().await?.refresh_token;
    f.auth().logout_session(&ended).await?;
    // What an earlier writer left: ended, without a reason.
    f.set(&ended, "end_reason = NULL").await?;

    let other: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status) \
         VALUES ('another', 'another@example.org', 'x', 'active') RETURNING id",
    )
    .fetch_one(f.pool())
    .await?;

    let now = chrono::Utc::now();
    let mut accepted = Vec::new();
    for (token, field, value) in [
        (&live, "revoked_at", json!(now)),
        (
            &live,
            "expires_at",
            json!(now + chrono::Duration::days(365)),
        ),
        (&live, "family_id", json!(Uuid::new_v4())),
        (&live, "user_id", json!(other)),
        (&live, "replaced_by", json!(Uuid::new_v4())),
        (&live, "token_hash", json!("0".repeat(64))),
        (&ended, "revoked_at", serde_json::Value::Null),
        (&ended, "end_reason", json!("signed_out")),
    ] {
        let id = f.row(token).await?.id.to_string();
        let fields = std::collections::HashMap::from([(field.to_string(), value.clone())]);
        let answer = sessions.partial_update(&id, fields).await;
        if !answer.is_err_and(|e| e.to_string().contains("field_not_writable")) {
            accepted.push(format!("{field} = {value}"));
        }
    }

    assert!(accepted.is_empty(), "accepted: {accepted:?}");
    assert!(f.row(&live).await?.live);
    assert!(!f.row(&ended).await?.live);
    Ok(())
}

/// Rows deleted before a delete ended the sign-in, or in SQL.
#[tokio::test]
async fn session_2_a_deleted_row_refreshes_nothing_and_can_still_be_signed_out() -> TestResult {
    const DELETED: &str = "metadata = jsonb_set(metadata, '{deleted_at}', to_jsonb(now()))";
    let f = fixture().await?;
    let token = f.sign_in().await?.refresh_token;
    f.set(&token, DELETED).await?;
    assert!(refused(&f.refresh(&token).await));
    assert_eq!(f.live_rows().await?, 0);

    // Nor does a retry within the grace bring a deleted successor back.
    let spent = f.sign_in().await?.refresh_token;
    let successor = f.refresh(&spent).await?.refresh_token;
    f.set(&successor, DELETED).await?;
    assert!(refused(&f.refresh(&spent).await));
    assert_eq!(f.live_rows().await?, 0);

    let token = f.sign_in().await?.refresh_token;
    f.set(&token, DELETED).await?;
    f.auth().logout_session(&token).await?;
    assert_eq!(f.live_rows().await?, 0, "the sign-out ended nothing");
    Ok(())
}

/// An account closed by a writer that ended no session.
#[tokio::test]
async fn session_2_a_closed_account_refreshes_nothing() -> TestResult {
    for closed in [
        "status = 'suspended'",
        "status = 'inactive'",
        "metadata = jsonb_set(metadata, '{deleted_at}', to_jsonb(now()))",
    ] {
        let f = fixture().await?;
        let token = f.sign_in().await?.refresh_token;
        sqlx::query(&format!("UPDATE users SET {closed} WHERE id = $1"))
            .bind(f.user)
            .execute(f.pool())
            .await?;
        assert!(refused(&f.refresh(&token).await), "{closed}");
    }
    Ok(())
}

// ── SESSION-5: the reason ───────────────────────────────────────────────────

#[tokio::test]
async fn session_5_a_session_that_ran_out_says_which_limit_it_met() -> TestResult {
    let f = fixture().await?;
    let expired = f.sign_in().await?.refresh_token;
    f.set(&expired, "expires_at = NOW() - INTERVAL '1 second'")
        .await?;
    let idle = f.sign_in().await?.refresh_token;
    f.set(&idle, "last_activity = NOW() - INTERVAL '8 days'")
        .await?;

    assert!(refused(&f.refresh(&expired).await));
    assert!(refused(&f.refresh(&idle).await));

    assert_eq!(f.reason(&expired).await?.as_deref(), Some("expired"));
    assert_eq!(f.reason(&idle).await?.as_deref(), Some("idle_timeout"));
    Ok(())
}

#[tokio::test]
async fn session_5_an_ending_says_who_or_what_ended_it() -> TestResult {
    let f = fixture().await?;
    let one = f.sign_in().await?.refresh_token;
    f.auth().logout_session(&one).await?;
    let every = f.sign_in().await?.refresh_token;
    f.auth().logout(f.user).await?;
    let changed = f.sign_in().await?.refresh_token;
    f.auth()
        .change_password(f.user, &f.email, PASSWORD, PASSWORD, PASSWORD, None)
        .await?;

    assert_eq!(f.reason(&one).await?.as_deref(), Some("signed_out"));
    assert_eq!(
        f.reason(&every).await?.as_deref(),
        Some("signed_out_everywhere")
    );
    assert_eq!(
        f.reason(&changed).await?.as_deref(),
        Some("credentials_changed")
    );

    // An operator's act through the repository, and the call that names no reason.
    let sessions = SessionRepository::new(f.pool().clone());
    let by_operator = f.sign_in().await?.refresh_token;
    let family = f.row(&by_operator).await?.family_id;
    sessions
        .end_family(family, SessionEndReason::EndedByOperator)
        .await?;
    let unnamed = f.sign_in().await?.refresh_token;
    sessions.revoke_all_user_sessions(f.user).await?;
    assert_eq!(
        f.reason(&by_operator).await?.as_deref(),
        Some("ended_by_operator")
    );
    assert_eq!(f.reason(&unnamed).await?, None);

    let suspended = f.sign_in().await?.refresh_token;
    let status = std::collections::HashMap::from([("status".to_string(), json!("suspended"))]);
    let user = f.user.to_string();
    let suspend = f.module.user_service.partial_update(&user, status);
    Box::pin(backbone_core::write_guard::as_transition(
        "suspend", suspend,
    ))
    .await?;
    assert_eq!(
        f.reason(&suspended).await?.as_deref(),
        Some("account_disabled")
    );
    assert_eq!(f.live_rows().await?, 0);
    Ok(())
}

#[tokio::test]
async fn session_5_an_earlier_ending_keeps_its_time_and_reason() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?.refresh_token;
    f.auth().logout_session(&token).await?;
    let ended = "SELECT revoked_at FROM sapiens.sessions WHERE user_id = $1";
    let before: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(ended)
        .bind(f.user)
        .fetch_one(f.pool())
        .await?;
    sqlx::query(
        "INSERT INTO sapiens.password_reset_tokens (id, user_id, token_hash, expires_at, is_used, metadata) \
         VALUES (gen_random_uuid(), $1, $2, NOW() + INTERVAL '15 minutes', FALSE, '{}'::jsonb)",
    )
    .bind(f.user)
    .bind(crypto::hash_token("424242"))
    .execute(f.pool())
    .await?;

    f.auth()
        .reset_password(&f.email, "424242", "ResetPassw0rd-9", "ResetPassw0rd-9")
        .await?;

    let after: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(ended)
        .bind(f.user)
        .fetch_one(f.pool())
        .await?;
    assert_eq!(after, before);
    assert_eq!(f.reason(&token).await?.as_deref(), Some("signed_out"));
    Ok(())
}

// ── SESSION-6: the sign-in in the access token ──────────────────────────────

#[tokio::test]
async fn session_6_every_token_of_a_sign_in_names_it_and_another_sign_in_differs() -> TestResult {
    let f = fixture().await?;
    let jwt = JwtService::new(JwtConfig::from_env());
    let sid = |tokens: &LoginResult| jwt.validate_token(&tokens.access_token).map(|c| c.sid);

    let login = f.sign_in().await?;
    let refreshed = f.refresh(&login.refresh_token).await?;
    let retried = f.refresh(&login.refresh_token).await?;
    let other = f.sign_in().await?;

    let family = Some(f.row(&login.refresh_token).await?.family_id);
    assert_eq!(sid(&login)?, family);
    assert_eq!(sid(&refreshed)?, family);
    assert_eq!(sid(&retried)?, family);
    assert_eq!(
        sid(&other)?,
        Some(f.row(&other.refresh_token).await?.family_id)
    );
    assert_ne!(sid(&other)?, family);
    Ok(())
}

// ── Signing out everywhere with a token that was just rotated away ──────────

#[tokio::test]
async fn session_7_an_old_token_signs_out_its_own_sign_in_only() -> TestResult {
    let f = fixture().await?;
    let router = create_public_auth_routes(PublicAuthState::new(
        f.module.auth_service.clone(),
        f.module.signup_policy_service.clone(),
        f.module.auth_throttle_service.clone(),
        f.module.device_trust_key_service.clone(),
    ));
    let sign_out = |token: &str| {
        let request = Request::builder()
            .method("POST")
            .uri("/logout")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "refresh_token": token }).to_string()));
        let router = router.clone();
        async move { Ok::<_, BoxError>(router.oneshot(request?).await?.status()) }
    };
    let spent = f.sign_in().await?.refresh_token;
    f.refresh(&spent).await?;
    f.sign_in().await?;

    assert_eq!(sign_out(&spent).await?, StatusCode::OK);
    assert_eq!(
        f.live_rows().await?,
        0,
        "the sign-out answered OK and ended nothing"
    );

    // The sign-in is over: its old token has no say over later ones.
    f.sign_in().await?;
    assert_eq!(sign_out(&spent).await?, StatusCode::OK);
    assert_eq!(f.live_rows().await?, 1);

    // A token spent longer ago than a client would retry it may be anybody's:
    // it ends its own sign-in and no other.
    let old = f.sign_in().await?.refresh_token;
    f.refresh(&old).await?;
    f.spent_earlier(&old, 120.0).await?;
    let family = f.row(&old).await?.family_id;
    assert_eq!(sign_out(&old).await?, StatusCode::OK);
    let live: Vec<Uuid> = sqlx::query_scalar(
        "SELECT family_id FROM sapiens.sessions WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(f.user)
    .fetch_all(f.pool())
    .await?;
    assert_eq!(live.len(), 1, "the other sign-in was ended too");
    assert!(!live.contains(&family), "its own sign-in goes on");
    Ok(())
}
