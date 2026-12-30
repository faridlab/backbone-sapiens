//! MFA-13: a sign-in held for its second step dies with the account's sessions.
//!
//! The password step of a two-step sign-in leaves a challenge open for minutes.
//! Whoever holds one proved the old password only, so a password reset or
//! change, a suspension and "sign out everywhere" must close it, also when they
//! run at the same moment. Runs on a real Postgres (`DATABASE_URL` names the
//! server); the moments are set with a second connection that holds the account
//! row.

use std::sync::{Arc, Once};
use std::time::Duration;

use backbone_sapiens::application::service::{
    AuthError, ClientInfo, LoginOutcome, MfaError, MfaPolicy, MfaPolicyError, MfaProof,
    MfaRequirement, MfaSubject,
};
use backbone_sapiens::domain::entity::SessionEndReason;
use backbone_sapiens::domain::mfa::totp::{step_at, TotpSeed};
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::infrastructure::persistence::SessionRepository;
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use sqlx::{PgPool, Postgres, Transaction};
use tokio::task::JoinHandle;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

const PASSWORD: &str = "Passw0rd-long";
const NEW_PASSWORD: &str = "NewPassw0rd-2";
const RESET_CODE: &str = "424242";

/// Which second step a sign-in waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// A code of the authenticator the person has.
    SecondFactor,
    /// Setting an authenticator up, as the host's policy requires.
    Enrolment,
}

#[derive(Debug, Clone, Copy)]
enum Ending {
    PasswordReset,
    PasswordChange,
    Suspension,
    SignOutEverywhere,
}

const ENDINGS: [Ending; 4] = [
    Ending::PasswordReset,
    Ending::PasswordChange,
    Ending::Suspension,
    Ending::SignOutEverywhere,
];

struct EnrolmentRequired;

#[async_trait::async_trait]
impl MfaPolicy for EnrolmentRequired {
    async fn requirement(&self, _: &MfaSubject<'_>) -> Result<MfaRequirement, MfaPolicyError> {
        Ok(MfaRequirement::Required { grace_until: None })
    }
}

/// An account whose sign-in waits for `held`, and what completes that step.
struct Fixture {
    db: TestDatabase,
    module: Arc<SapiensModule>,
    user: Uuid,
    email: String,
    held: Held,
    backup_code: String,
}

/// An open second step: the token, and the code that would complete it.
#[derive(Clone)]
struct Challenge {
    token: String,
    code: String,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    /// The password step, answering what the second step needs. For an
    /// enrolment the authenticator is already set up and shows its first code.
    async fn password_step(&self) -> Result<Challenge, BoxError> {
        let auth = &self.module.auth_service;
        let client = ClientInfo::unknown();
        match auth.login(&self.email, PASSWORD, false, &client).await? {
            LoginOutcome::MfaRequired(issued) => Ok(Challenge {
                token: issued.token,
                code: self.backup_code.clone(),
            }),
            LoginOutcome::MfaEnrolmentRequired(issued) => {
                let start = auth
                    .start_mfa_enrolment_login(&issued.token, &client)
                    .await?;
                Ok(Challenge {
                    token: issued.token,
                    code: current_code(&start.secret)?,
                })
            }
            LoginOutcome::Tokens { .. } => Err("the sign-in was not held".into()),
        }
    }

    fn second_step(&self, open: Challenge) -> JoinHandle<Result<(), AuthError>> {
        let (module, held) = (self.module.clone(), self.held);
        tokio::spawn(async move { finish(&module, held, &open).await })
    }

    async fn end(&self, ending: Ending) -> TestResult {
        let auth = &self.module.auth_service;
        match ending {
            Ending::PasswordReset => {
                sqlx::query(
                    "INSERT INTO sapiens.password_reset_tokens (id, user_id, token_hash, expires_at, is_used, metadata) \
                     VALUES (gen_random_uuid(), $1, $2, NOW() + INTERVAL '15 minutes', FALSE, '{}'::jsonb)",
                )
                .bind(self.user)
                .bind(crypto::hash_token(RESET_CODE))
                .execute(self.pool())
                .await?;
                auth.reset_password(&self.email, RESET_CODE, NEW_PASSWORD, NEW_PASSWORD)
                    .await?;
            }
            Ending::PasswordChange => {
                auth.change_password(
                    self.user,
                    &self.email,
                    PASSWORD,
                    NEW_PASSWORD,
                    NEW_PASSWORD,
                    Some(Uuid::new_v4()),
                )
                .await?;
            }
            Ending::Suspension => {
                let status = std::collections::HashMap::from([(
                    "status".to_string(),
                    serde_json::json!("suspended"),
                )]);
                let user = self.user.to_string();
                let suspend = self.module.user_service.partial_update(&user, status);
                Box::pin(backbone_core::write_guard::as_transition(
                    "suspend", suspend,
                ))
                .await?;
                // Lifted again within the minutes the challenge would live.
                sqlx::query("UPDATE users SET status = 'active' WHERE id = $1")
                    .bind(self.user)
                    .execute(self.pool())
                    .await?;
            }
            Ending::SignOutEverywhere => {
                auth.logout(self.user).await?;
            }
        }
        Ok(())
    }

    async fn live_sessions(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM sapiens.sessions WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(self.user)
        .fetch_one(self.pool())
        .await
    }

    /// Hold the account row, as an ending does from its first statement on.
    async fn hold_account(&self) -> Result<Transaction<'static, Postgres>, BoxError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE")
            .bind(self.user)
            .execute(&mut *tx)
            .await?;
        Ok(tx)
    }

    /// Wait until somebody is blocked on a lock, or `task` is done without.
    async fn until_blocked_or_done<T>(&self, task: &JoinHandle<T>) -> TestResult {
        for _ in 0..2_000 {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock')",
            )
            .fetch_one(self.pool())
            .await?;
            if blocked || task.is_finished() {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        Err("the task neither blocked nor finished".into())
    }
}

async fn finish(module: &SapiensModule, held: Held, open: &Challenge) -> Result<(), AuthError> {
    let (auth, client) = (&module.auth_service, ClientInfo::unknown());
    match held {
        Held::SecondFactor => {
            let proof = MfaProof::BackupCode(open.code.clone());
            auth.complete_mfa_login(&open.token, &proof, &client)
                .await
                .map(drop)
        }
        Held::Enrolment => auth
            .complete_mfa_enrolment_login(&open.token, &open.code, &client)
            .await
            .map(drop),
    }
}

fn current_code(secret: &str) -> Result<String, BoxError> {
    let now = u64::try_from(chrono::Utc::now().timestamp())?;
    let seed = TotpSeed::from_base32(secret).map_err(|_| "the secret is base32")?;
    Ok(seed.code_at_step(step_at(now)).as_digits())
}

fn challenge_refused<T>(answer: &Result<T, AuthError>) -> bool {
    matches!(answer, Err(AuthError::Mfa(MfaError::ChallengeInvalid)))
}

async fn fixture(held: Held) -> Result<Fixture, BoxError> {
    static KEY: Once = Once::new();
    KEY.call_once(|| {
        std::env::set_var("CREDENTIAL_MASTER_KEY", "0123456789abcdef0123456789abcdef");
    });
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = Arc::new(
        SapiensModule::builder()
            .with_database(db.pool().clone())
            .with_mfa_policy(Arc::new(EnrolmentRequired))
            .build()?,
    );
    let tag = Uuid::new_v4().simple().to_string();
    let email = format!("held-{tag}@example.org");
    let user: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("held{}", tag.get(..12).ok_or("a short tag")?))
    .bind(&email)
    .bind(crypto::hash_password(PASSWORD)?)
    .fetch_one(db.pool())
    .await?;
    let mut backup_code = String::new();
    if held == Held::SecondFactor {
        let (mfa, client) = (&module.mfa_service, ClientInfo::unknown());
        let start = mfa.start_enrolment(user, None, &client).await?;
        let codes = mfa
            .confirm_enrolment(user, &current_code(&start.secret)?, &client)
            .await?;
        backup_code = codes.first().ok_or("backup codes")?.as_str().to_string();
    }
    Ok(Fixture {
        db,
        module,
        user,
        email,
        held,
        backup_code,
    })
}

#[tokio::test]
async fn mfa_13_a_held_sign_in_does_not_outlive_an_ending() -> TestResult {
    let mut survived = Vec::new();
    for held in [Held::SecondFactor, Held::Enrolment] {
        for ending in ENDINGS {
            let f = fixture(held).await?;
            let open = f.password_step().await?;

            f.end(ending).await?;

            let answer = finish(&f.module, held, &open).await;
            if !challenge_refused(&answer) || f.live_sessions().await? > 0 {
                survived.push((held, ending, answer.err().map(|e| e.to_string())));
            }
            let status = f.module.mfa_service.status(f.user).await?;
            if status.enrolment_pending {
                survived.push((held, ending, Some("the authenticator is pending".into())));
            }
        }
    }
    assert!(survived.is_empty(), "a held sign-in outlived {survived:?}");
    Ok(())
}

#[tokio::test]
async fn mfa_13_a_second_step_under_way_opens_no_session_after_an_ending() -> TestResult {
    let mut survived = Vec::new();
    for held in [Held::SecondFactor, Held::Enrolment] {
        let f = fixture(held).await?;
        let open = f.password_step().await?;
        let mut ending = f.hold_account().await?;
        let step = f.second_step(open);
        f.until_blocked_or_done(&step).await?;

        SessionRepository::end_all_for_user_on_tx(
            &mut ending,
            f.user,
            SessionEndReason::SignedOutEverywhere,
        )
        .await?;
        ending.commit().await?;

        let answer = step.await?;
        if !challenge_refused(&answer) || f.live_sessions().await? > 0 {
            survived.push((held, answer.err().map(|e| e.to_string())));
        }
        // Nor may the authenticator of whoever held it guard the account now.
        if held == Held::Enrolment && f.module.mfa_service.is_enrolled(f.user).await? {
            survived.push((held, Some("the authenticator was activated".into())));
        }
    }
    assert!(survived.is_empty(), "outlived the ending: {survived:?}");
    Ok(())
}

#[tokio::test]
async fn mfa_13_a_password_step_that_checked_the_old_password_holds_nothing() -> TestResult {
    let mut survived = Vec::new();
    for held in [Held::SecondFactor, Held::Enrolment] {
        let f = fixture(held).await?;
        let mut reset = f.hold_account().await?;
        sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
            .bind(f.user)
            .bind(crypto::hash_password(NEW_PASSWORD)?)
            .execute(&mut *reset)
            .await?;
        SessionRepository::end_all_for_user_on_tx(
            &mut reset,
            f.user,
            SessionEndReason::CredentialsChanged,
        )
        .await?;
        let (module, email) = (f.module.clone(), f.email.clone());
        let login = tokio::spawn(async move {
            let client = ClientInfo::unknown();
            module
                .auth_service
                .login(&email, PASSWORD, false, &client)
                .await
        });
        f.until_blocked_or_done(&login).await?;
        reset.commit().await?;

        if !matches!(login.await?, Err(AuthError::InvalidCredentials)) {
            survived.push(held);
        }
    }
    assert!(
        survived.is_empty(),
        "the old password was held for {survived:?}"
    );
    Ok(())
}
