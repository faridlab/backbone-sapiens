//! Ending sessions against a refresh or a sign-in that runs at the same time,
//! on a real Postgres (`DATABASE_URL` names the server).
//!
//! The interleaving is controlled, not timed: the test holds one row lock from
//! a connection of its own, starts the first actor and waits until Postgres
//! reports it blocked, starts the second and waits for that one too, and only
//! then lets go. Postgres serves the waiters in the order they came.
//!
//! - SESSION-1: one refresh token leaves one live row, however many requests
//!   present it at once.
//! - SESSION-2: once an ending has committed, no live row of its scope exists,
//!   whichever of the two came first.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use backbone_sapiens::application::service::{AuthError, AuthService, ClientInfo};
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres, Transaction};
use tokio::task::JoinHandle;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

const PASSWORD: &str = "Passw0rd-long";
const NEW_PASSWORD: &str = "ResetPassw0rd-9";
const RESET_CODE: &str = "424242";

/// Every way the module ends sessions while the person may be refreshing.
#[derive(Debug, Clone, Copy)]
enum Ending {
    SignOut,
    SignOutEverywhere,
    PasswordReset,
    PasswordChange,
    Suspension,
}

const ENDINGS: [Ending; 5] = [
    Ending::SignOut,
    Ending::SignOutEverywhere,
    Ending::PasswordReset,
    Ending::PasswordChange,
    Ending::Suspension,
];

struct Fixture {
    // Dropped last: the database goes when the test is done with it.
    pool: PgPool,
    module: Arc<SapiensModule>,
    user: Uuid,
    email: String,
    db: TestDatabase,
}

impl Fixture {
    fn auth(&self) -> Arc<AuthService> {
        self.module.auth_service.clone()
    }

    async fn sign_in(&self) -> Result<String, BoxError> {
        let tokens = self
            .auth()
            .login(&self.email, PASSWORD, false, &ClientInfo::unknown())
            .await?
            .tokens()
            .ok_or("the user has no second step")?;
        Ok(tokens.refresh_token)
    }

    fn refresh(&self, token: &str) -> JoinHandle<Result<String, AuthError>> {
        let (auth, token) = (self.auth(), token.to_string());
        tokio::spawn(async move { auth.refresh_token(&token).await.map(|t| t.refresh_token) })
    }

    fn end(&self, ending: Ending, token: &str) -> JoinHandle<Result<(), String>> {
        let (module, token) = (self.module.clone(), token.to_string());
        let (user, email) = (self.user, self.email.clone());
        tokio::spawn(
            async move { Box::pin(run_ending(&module, ending, user, &email, &token)).await },
        )
    }

    async fn live_rows(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM sapiens.sessions WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(self.user)
        .fetch_one(&self.pool)
        .await
    }

    /// Hold the row `token` names, so whoever wants to write it waits.
    async fn hold_session(&self, token: &str) -> Result<Transaction<'static, Postgres>, BoxError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT 1 FROM sapiens.sessions WHERE token_hash = $1 FOR UPDATE")
            .bind(crypto::hash_token(token))
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }

    /// Hold the account row, so whoever wants to write it waits.
    async fn hold_account(&self) -> Result<Transaction<'static, Postgres>, BoxError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
            .bind(self.user)
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }

    /// Whether the blocked connection is at the statement that follows the limit.
    async fn waits_for_the_locking_statement(&self) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT bool_and(query LIKE '%FROM users WHERE id = $1 FOR NO KEY UPDATE%') \
             FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(&self.pool)
        .await
    }

    /// Wait until `count` connections of this database are blocked on a lock.
    async fn until_blocked(&self, count: i64) -> TestResult {
        for _ in 0..2_000 {
            let blocked: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(self.db.pool())
            .await?;
            if blocked >= count {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        Err(format!("{count} blocked connections never showed up").into())
    }
}

async fn run_ending(
    module: &SapiensModule,
    ending: Ending,
    user: Uuid,
    email: &str,
    token: &str,
) -> Result<(), String> {
    let auth = &module.auth_service;
    let done = match ending {
        Ending::SignOut => auth.logout_session(token).await.map(drop),
        Ending::SignOutEverywhere => auth.logout(user).await.map(drop),
        Ending::PasswordReset => {
            auth.reset_password(email, RESET_CODE, NEW_PASSWORD, NEW_PASSWORD)
                .await
        }
        Ending::PasswordChange => {
            auth.change_password(user, email, PASSWORD, NEW_PASSWORD, NEW_PASSWORD, None)
                .await
        }
        Ending::Suspension => {
            let suspended = std::collections::HashMap::from([(
                "status".to_string(),
                serde_json::json!("suspended"),
            )]);
            let user = user.to_string();
            let suspend = module.user_service.partial_update(&user, suspended);
            return Box::pin(backbone_core::write_guard::as_transition(
                "suspend", suspend,
            ))
            .await
            .map(drop)
            .map_err(|e| e.to_string());
        }
    };
    done.map_err(|e| e.to_string())
}

/// An active account that can sign in with [`PASSWORD`] and reset with [`RESET_CODE`].
async fn fixture() -> Result<Fixture, BoxError> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let pool = PgPoolOptions::new()
        .max_connections(24)
        .connect_with((*db.pool().connect_options()).clone())
        .await?;
    let module = Arc::new(
        SapiensModule::builder()
            .with_database(pool.clone())
            .build()?,
    );
    let tag = Uuid::new_v4().simple().to_string();
    let email = format!("race-{tag}@example.org");
    let user: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("race{}", tag.get(..12).ok_or("a short tag")?))
    .bind(&email)
    .bind(crypto::hash_password(PASSWORD)?)
    .fetch_one(&pool)
    .await?;
    sqlx::query(
        "INSERT INTO sapiens.password_reset_tokens (id, user_id, token_hash, expires_at, is_used, metadata) \
         VALUES (gen_random_uuid(), $1, $2, NOW() + INTERVAL '15 minutes', FALSE, '{}'::jsonb)",
    )
    .bind(user)
    .bind(crypto::hash_token(RESET_CODE))
    .execute(&pool)
    .await?;
    Ok(Fixture {
        pool,
        module,
        user,
        email,
        db,
    })
}

#[tokio::test]
async fn session_1_two_refreshes_of_one_token_leave_one_live_row() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;

    let held = f.hold_session(&token).await?;
    let first = f.refresh(&token);
    f.until_blocked(1).await?;
    let second = f.refresh(&token);
    f.until_blocked(2).await?;
    held.commit().await?;
    let (first, second) = (first.await?, second.await?);

    assert!(first.is_ok(), "the first refresh was refused");
    assert_eq!(
        f.live_rows().await?,
        1,
        "one sign-in has several live lines (second refresh ok: {})",
        second.is_ok()
    );
    Ok(())
}

#[tokio::test]
async fn session_2_an_ending_that_commits_first_is_not_undone_by_a_refresh() -> TestResult {
    let mut survived = Vec::new();
    for ending in ENDINGS {
        let f = fixture().await?;
        let token = f.sign_in().await?;

        let held = f.hold_session(&token).await?;
        let ended = f.end(ending, &token);
        f.until_blocked(1).await?;
        let refreshed = f.refresh(&token);
        f.until_blocked(2).await?;
        held.commit().await?;
        ended.await??;
        let refreshed = refreshed.await?;

        if refreshed.is_ok() || f.live_rows().await? > 0 {
            survived.push(ending);
        }
    }
    assert!(survived.is_empty(), "a refresh undid {survived:?}");
    Ok(())
}

#[tokio::test]
async fn session_2_an_ending_during_a_refresh_ends_its_successor_too() -> TestResult {
    let mut survived = Vec::new();
    for ending in ENDINGS {
        let f = fixture().await?;
        let token = f.sign_in().await?;

        let held = f.hold_session(&token).await?;
        let refreshed = f.refresh(&token);
        f.until_blocked(1).await?;
        let ended = f.end(ending, &token);
        f.until_blocked(2).await?;
        held.commit().await?;
        let successor = refreshed.await??;
        ended.await??;

        // The end is stamped when it happens, not when the ending began to wait:
        // the refresh it waited for has issued an access token since.
        let in_order: bool = sqlx::query_scalar(
            "SELECT COALESCE(bool_and(next.revoked_at >= spent.revoked_at), FALSE) FROM sapiens.sessions spent \
             JOIN sapiens.sessions next ON next.id = spent.replaced_by WHERE spent.user_id = $1",
        )
        .bind(f.user)
        .fetch_one(&f.pool)
        .await?;
        let live = f.live_rows().await? > 0;
        assert!(live || in_order, "{ending:?} is dated before the refresh");
        if live || f.auth().refresh_token(&successor).await.is_ok() {
            survived.push(ending);
        }
    }
    assert!(survived.is_empty(), "a successor outlived {survived:?}");
    Ok(())
}

#[tokio::test]
async fn session_2_a_sign_in_that_checked_the_old_state_opens_no_session_after_the_ending(
) -> TestResult {
    let mut survived = Vec::new();
    for ending in [Ending::PasswordReset, Ending::Suspension] {
        let f = fixture().await?;

        let held = f.hold_account().await?;
        let ended = f.end(ending, "");
        f.until_blocked(1).await?;
        let (auth, email) = (f.auth(), f.email.clone());
        let signed_in = tokio::spawn(async move {
            auth.login(&email, PASSWORD, false, &ClientInfo::unknown())
                .await
                .map(drop)
        });
        f.until_blocked(2).await?;
        held.commit().await?;
        ended.await??;
        let signed_in = signed_in.await?;

        if signed_in.is_ok() || f.live_rows().await? > 0 {
            survived.push(ending);
        }
    }
    assert!(survived.is_empty(), "a sign-in outlived {survived:?}");
    Ok(())
}

#[tokio::test]
async fn session_2_a_password_change_that_checked_the_old_password_does_not_undo_a_reset(
) -> TestResult {
    let f = fixture().await?;

    let held = f.hold_account().await?;
    let reset = f.end(Ending::PasswordReset, "");
    f.until_blocked(1).await?;
    let (auth, user, email) = (f.auth(), f.user, f.email.clone());
    let changed = tokio::spawn(async move {
        let other = "Another-Passw0rd-1";
        auth.change_password(user, &email, PASSWORD, other, other, None)
            .await
    });
    f.until_blocked(2).await?;
    held.commit().await?;
    reset.await??;
    let changed = changed.await?;

    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(f.user)
        .fetch_one(&f.pool)
        .await?;
    assert!(
        crypto::verify_password(NEW_PASSWORD, &hash)?,
        "the old password replaced the one the reset set"
    );
    assert!(changed.is_err(), "the overtaken change reported success");
    Ok(())
}

/// Several clients per sign-in refresh its newest token in a loop, as a thief
/// who wants to stay signed in would, while the person signs out everywhere once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn session_2_a_crowd_of_refreshes_does_not_survive_one_sign_out() -> TestResult {
    const SIGN_INS: usize = 4;
    const CLIENTS: usize = 16;
    const ROUNDS: usize = 12;
    for round in 0..ROUNDS {
        let f = fixture().await?;
        let mut newest = Vec::new();
        for _ in 0..SIGN_INS {
            newest.push(Arc::new(tokio::sync::Mutex::new(f.sign_in().await?)));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let rotations = Arc::new(AtomicUsize::new(0));
        let clients: Vec<_> = (0..CLIENTS)
            .zip(newest.iter().cycle())
            .map(|(_, newest)| {
                tokio::spawn(keep_refreshing(
                    f.auth(),
                    newest.clone(),
                    stop.clone(),
                    rotations.clone(),
                ))
            })
            .collect();
        // Sign out in the middle of the traffic, at another point every round.
        while rotations.load(Ordering::Relaxed) < 20 + 7 * round {
            assert!(
                !clients.iter().any(JoinHandle::is_finished),
                "round {round}: a client stopped early"
            );
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert!(f.live_rows().await? > 0, "round {round}: nothing to end");

        f.auth().logout(f.user).await?;
        let live_at_once = f.live_rows().await?;
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.store(true, Ordering::Relaxed);
        for client in clients {
            client.await??;
        }

        assert_eq!(
            live_at_once, 0,
            "round {round}: live right after the sign-out"
        );
        assert_eq!(
            f.live_rows().await?,
            0,
            "round {round}: a session came back"
        );
    }
    Ok(())
}

async fn keep_refreshing(
    auth: Arc<AuthService>,
    newest: Arc<tokio::sync::Mutex<String>>,
    stop: Arc<AtomicBool>,
    rotations: Arc<AtomicUsize>,
) -> Result<(), String> {
    while !stop.load(Ordering::Relaxed) {
        let token = newest.lock().await.clone();
        match auth.refresh_token(&token).await {
            Ok(tokens) => {
                let mut newest = newest.lock().await;
                if *newest == token {
                    *newest = tokens.refresh_token;
                }
                rotations.fetch_add(1, Ordering::Relaxed);
            }
            Err(AuthError::Validation(_)) => tokio::task::yield_now().await,
            Err(other) => return Err(format!("a refresh broke: {other}")),
        }
    }
    Ok(())
}

/// A write that names a session holds that row for its foreign key, and may
/// touch the account afterwards. A refresh of the same token holds the account
/// by then; neither may wait for the other for good.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn session_2_a_refresh_does_not_deadlock_with_a_write_that_names_the_session() -> TestResult {
    let f = fixture().await?;
    let token = f.sign_in().await?;
    let mut writer = f.pool.begin().await?;
    sqlx::query(
        "INSERT INTO sapiens.security_events (event_type, severity, session_id) \
         SELECT 'suspicious_login', 'low', id FROM sapiens.sessions WHERE token_hash = $1",
    )
    .bind(crypto::hash_token(&token))
    .execute(&mut *writer)
    .await?;
    let refresh = f.refresh(&token);
    // It either waits for the row the writer holds, or is done without it.
    for _ in 0..100 {
        if refresh.is_finished() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let touched = sqlx::query("UPDATE users SET last_login = now() WHERE id = $1")
        .bind(f.user)
        .execute(&mut *writer)
        .await;

    assert!(touched.is_ok(), "the writer lost: {touched:?}");
    writer.commit().await?;
    assert!(refresh.await?.is_ok(), "the refresh lost");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_reset_code_resets_the_password_once() -> TestResult {
    let f = fixture().await?;
    let hold = f.hold_account().await?;
    let reset = |password: &'static str| {
        let (auth, email) = (f.auth(), f.email.clone());
        tokio::spawn(async move {
            auth.reset_password(&email, RESET_CODE, password, password)
                .await
        })
    };
    let (one, two) = (reset("FirstPassw0rd-1"), reset("SecondPassw0rd-2"));
    f.until_blocked(2).await?;
    hold.commit().await?;

    let answers = [one.await?, two.await?];

    let accepted = answers.iter().filter(|a| a.is_ok()).count();
    assert_eq!(accepted, 1, "{answers:?}");
    Ok(())
}

/// The wait for the account has a limit only when the first statement that
/// needs the account is the one that follows the limit.
#[tokio::test]
async fn session_2_whoever_waits_for_the_account_waits_with_a_limit() -> TestResult {
    let mut unlimited = Vec::new();
    // A suspension writes the account row itself, like any other generic write.
    let own_endings = ENDINGS
        .into_iter()
        .filter(|e| !matches!(e, Ending::Suspension));
    for ending in own_endings {
        let f = fixture().await?;
        let token = f.sign_in().await?;
        let held = f.hold_account().await?;
        let ended = f.end(ending, &token);
        f.until_blocked(1).await?;
        if !f.waits_for_the_locking_statement().await? {
            unlimited.push(format!("{ending:?}"));
        }
        held.rollback().await?;
        ended.await??;
    }

    let f = fixture().await?;
    let held = f.hold_account().await?;
    let (auth, email) = (f.auth(), f.email.clone());
    let sign_in = tokio::spawn(async move {
        auth.login(&email, PASSWORD, false, &ClientInfo::unknown())
            .await
            .map(drop)
    });
    f.until_blocked(1).await?;
    if !f.waits_for_the_locking_statement().await? {
        unlimited.push("SignIn".into());
    }
    held.rollback().await?;
    sign_in.await??;
    let recorded: bool =
        sqlx::query_scalar("SELECT last_login IS NOT NULL FROM users WHERE id = $1")
            .bind(f.user)
            .fetch_one(&f.pool)
            .await?;

    assert!(recorded, "the sign-in is not on record");
    assert!(unlimited.is_empty(), "wait without a limit: {unlimited:?}");
    Ok(())
}
