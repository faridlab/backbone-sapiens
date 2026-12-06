//! Two-factor sign-in (TOTP) against a real Postgres.
//!
//! Every test gets its own migrated database from `backbone-testing`
//! (`DATABASE_URL` names the server). The rules proved here are declared in
//! `schema/hooks/mfa_device.hook.yaml` under the ids they name:
//!
//! - MFA-1: a code of the current step, or one step either side, is accepted.
//! - MFA-2: a code is accepted once; the same code, or an older one, is a replay.
//! - MFA-3: five refused codes lock the device; a right code is then refused too.
//! - MFA-4: the seed is stored sealed, never as the base32 the user saw.
//! - MFA-5: enrolment counts only once confirmed by a code; it sets
//!   `mfa_enabled` and answers ten backup codes once.
//! - MFA-6: backup codes are stored only as argon2id hashes; no plain column remains.
//! - MFA-7: a backup code verifies once.
//! - MFA-8: regenerating needs a current code; turning off needs a code or backup code.
//! - MFA-9: an enrolled user's password sign-in answers a single-use challenge,
//!   limited in attempts and time, and only the second step answers tokens.
//! - MFA-10: the host's policy can require enrolment; past the grace, sign-in
//!   answers `enrolment_required` and completes through enrolment.
//! - MFA-11: the self-service routes that check a code or a backup code are
//!   throttled per user and per client address, before any code is checked.

use std::sync::{Arc, Once};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::{Extension, Router};
use backbone_auth::middleware::AuthContext;
use backbone_sapiens::application::service::{
    AuthError, ClientInfo, LoginOutcome, MfaError, MfaPolicy, MfaPolicyError, MfaProof,
    MfaRequirement, MfaService, MfaSubject,
};
use backbone_sapiens::domain::mfa::totp::{step_at, TotpSeed};
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::presentation::http::{
    create_mfa_routes, create_public_auth_routes, MfaRoutesState, PublicAuthState,
};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use chrono::{Duration, Utc};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

const PASSWORD: &str = "Passw0rd-long";

/// Seal seeds under a fixed test key (the module fails closed without one).
fn master_key() {
    static SET: Once = Once::new();
    SET.call_once(|| {
        std::env::set_var("CREDENTIAL_MASTER_KEY", "0123456789abcdef0123456789abcdef");
    });
}

fn client() -> ClientInfo {
    ClientInfo {
        ip: "10.9.0.1".into(),
        user_agent: Some("mfa-live-test".into()),
    }
}

fn now_unix() -> u64 {
    u64::try_from(Utc::now().timestamp()).expect("after 1970")
}

/// The code an authenticator holding `secret` shows `offset` steps from now.
fn code_for(secret: &str, offset: i64) -> String {
    let seed = TotpSeed::from_base32(secret).expect("the secret is base32");
    let step = step_at(now_unix())
        .checked_add_signed(offset)
        .expect("a step after the epoch");
    seed.code_at_step(step).as_digits()
}

/// A code that is not the authenticator's for any step of the window.
fn wrong_code(secret: &str) -> String {
    let taken: Vec<String> = (-1..=1).map(|o| code_for(secret, o)).collect();
    (0..1_000_000u32)
        .map(|n| format!("{n:06}"))
        .find(|c| !taken.contains(c))
        .expect("a free code")
}

struct Fixture {
    db: TestDatabase,
    module: SapiensModule,
}

impl Fixture {
    fn pool(&self) -> &PgPool {
        self.db.pool()
    }
}

async fn fixture_with(
    policy: Option<Arc<dyn MfaPolicy>>,
) -> Result<Fixture, Box<dyn std::error::Error + Send + Sync>> {
    master_key();
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let mut builder = SapiensModule::builder()
        .with_database(db.pool().clone())
        .with_mfa_issuer("Acme");
    if let Some(policy) = policy {
        builder = builder.with_mfa_policy(policy);
    }
    let module = builder.build()?;
    Ok(Fixture { db, module })
}

async fn fixture() -> Result<Fixture, Box<dyn std::error::Error + Send + Sync>> {
    fixture_with(None).await
}

/// An active, verified user who signs in with [`PASSWORD`]. Answers id and email.
async fn seed_user(
    pool: &PgPool,
) -> Result<(Uuid, String), Box<dyn std::error::Error + Send + Sync>> {
    let tag = Uuid::new_v4().simple().to_string();
    let email = format!("mfa-{tag}@example.org");
    let hash = crypto::hash_password(PASSWORD)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ($1, $2, $3, 'active', TRUE) RETURNING id",
    )
    .bind(format!("mfa{}", &tag[..12]))
    .bind(&email)
    .bind(hash)
    .fetch_one(pool)
    .await?;
    Ok((id, email))
}

/// Enrol `user` fully; answers the base32 secret and the backup codes.
async fn enrol(
    mfa: &MfaService,
    user: Uuid,
) -> Result<(String, Vec<String>), Box<dyn std::error::Error + Send + Sync>> {
    let start = mfa.start_enrolment(user, None, &client()).await?;
    let codes = mfa
        .confirm_enrolment(user, &code_for(&start.secret, 0), &client())
        .await?;
    Ok((
        start.secret,
        codes.iter().map(|c| c.as_str().to_string()).collect(),
    ))
}

#[tokio::test]
async fn mfa_1_2_4_5_enrolment_is_confirmed_by_a_code_and_codes_are_single_use() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let mfa = &fx.module.mfa_service;

    let start = mfa.start_enrolment(user, Some("Phone"), &client()).await?;
    assert_eq!(start.secret.len(), 32, "a 160-bit seed in base32");
    assert!(
        start.otpauth_url.starts_with("otpauth://totp/Acme:"),
        "{}",
        start.otpauth_url
    );
    assert!(start
        .otpauth_url
        .contains(&format!("secret={}", start.secret)));
    assert!(start.otpauth_url.contains(&email.replace('@', "%40")));

    // MFA-5: a pending device is not an enrolment.
    assert!(!mfa.is_enrolled(user).await?);
    let status = mfa.status(user).await?;
    assert!(status.enrolment_pending && !status.enrolled);

    // MFA-4: stored sealed, never as the base32 the user saw.
    let (secret, totp_secret): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT secret, totp_secret FROM sapiens.mfa_devices WHERE id = $1")
            .bind(start.device_id)
            .fetch_one(fx.pool())
            .await?;
    let secret = secret.expect("the sealed seed is stored");
    assert!(secret.starts_with("k1:"), "{secret}");
    assert!(!secret.contains(&start.secret));
    assert!(
        totp_secret.is_none(),
        "no plain-text seed column is written"
    );

    // A malformed code is refused before anything is counted.
    assert!(matches!(
        mfa.confirm_enrolment(user, "12345", &client()).await,
        Err(MfaError::CodeMalformed)
    ));

    let codes = mfa
        .confirm_enrolment(user, &code_for(&start.secret, 0), &client())
        .await?;
    assert_eq!(codes.len(), 10);
    assert!(mfa.is_enrolled(user).await?);
    let enabled: bool =
        sqlx::query_scalar("SELECT mfa_enabled FROM sapiens.user_settings WHERE user_id = $1")
            .bind(user)
            .fetch_one(fx.pool())
            .await?;
    assert!(enabled, "MFA-5: confirming turns mfa_enabled on");

    // MFA-2: the confirming code is spent.
    assert!(matches!(
        mfa.verify_code(user, &code_for(&start.secret, 0)).await,
        Err(MfaError::CodeReplayed)
    ));
    // MFA-1: the next step's code is inside the window and accepted once.
    mfa.verify_code(user, &code_for(&start.secret, 1)).await?;
    assert!(matches!(
        mfa.verify_code(user, &code_for(&start.secret, 1)).await,
        Err(MfaError::CodeReplayed)
    ));
    // MFA-2: an older code after a newer one is a replay too.
    assert!(matches!(
        mfa.verify_code(user, &code_for(&start.secret, 0)).await,
        Err(MfaError::CodeReplayed)
    ));
    // MFA-1: two steps out is outside the window.
    assert!(matches!(
        mfa.verify_code(user, &code_for(&start.secret, 3)).await,
        Err(MfaError::CodeInvalid)
    ));

    // A second enrolment is refused while one is confirmed.
    assert!(matches!(
        mfa.start_enrolment(user, None, &client()).await,
        Err(MfaError::AlreadyEnrolled)
    ));
    Ok(())
}

#[tokio::test]
async fn mfa_5_restarting_enrolment_replaces_the_pending_device() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    let mfa = &fx.module.mfa_service;
    let first = mfa.start_enrolment(user, None, &client()).await?;
    let second = mfa.start_enrolment(user, None, &client()).await?;
    assert_ne!(first.secret, second.secret);
    let pending: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sapiens.mfa_devices WHERE user_id = $1")
            .bind(user)
            .fetch_one(fx.pool())
            .await?;
    assert_eq!(pending, 1, "the abandoned enrolment is gone");
    // The first secret no longer confirms anything.
    assert!(matches!(
        mfa.confirm_enrolment(user, &code_for(&first.secret, 0), &client())
            .await,
        Err(MfaError::CodeInvalid)
    ));
    mfa.confirm_enrolment(user, &code_for(&second.secret, 0), &client())
        .await?;
    assert!(matches!(
        mfa.confirm_enrolment(user, &code_for(&second.secret, 1), &client())
            .await,
        Err(MfaError::NoPendingEnrolment)
    ));
    Ok(())
}

#[tokio::test]
async fn unique_device_name_is_held_on_enrolment() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    sqlx::query(
        "INSERT INTO sapiens.mfa_devices (user_id, device_type, device_name, secret, enrollment_ip) \
         VALUES ($1, 'sms', 'Phone', 'an-sms-device-secret', '10.0.0.1')",
    )
    .bind(user)
    .execute(fx.pool())
    .await?;
    let refused = fx
        .module
        .mfa_service
        .start_enrolment(user, Some("Phone"), &client())
        .await;
    assert!(matches!(refused, Err(MfaError::DuplicateDeviceName)));
    assert_eq!(
        refused.err().map(|e| e.code()),
        Some("DUPLICATE_DEVICE_NAME")
    );
    Ok(())
}

#[tokio::test]
async fn mfa_2_two_requests_with_one_code_accept_it_once() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    let mfa = fx.module.mfa_service.clone();
    let (secret, _) = enrol(&mfa, user).await?;
    let code = code_for(&secret, 1);
    let (a, b) = tokio::join!(mfa.verify_code(user, &code), mfa.verify_code(user, &code));
    assert_eq!(
        usize::from(a.is_ok()) + usize::from(b.is_ok()),
        1,
        "exactly one of {a:?} / {b:?} is accepted"
    );
    Ok(())
}

#[tokio::test]
async fn mfa_3_five_refused_codes_lock_the_device() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    let mfa = &fx.module.mfa_service;
    let (secret, backup) = enrol(mfa, user).await?;
    let wrong = wrong_code(&secret);
    for attempt in 1..=5 {
        assert!(
            matches!(
                mfa.verify_code(user, &wrong).await,
                Err(MfaError::CodeInvalid)
            ),
            "attempt {attempt}"
        );
    }
    // Locked: even the right code is not checked.
    assert!(matches!(
        mfa.verify_code(user, &code_for(&secret, 1)).await,
        Err(MfaError::DeviceLocked)
    ));
    let locked_until: Option<chrono::DateTime<Utc>> =
        sqlx::query_scalar("SELECT locked_until FROM sapiens.mfa_devices WHERE user_id = $1 AND verified_at IS NOT NULL")
            .bind(user)
            .fetch_one(fx.pool())
            .await?;
    let until = locked_until.expect("the device is locked");
    assert!(
        until > Utc::now() + Duration::minutes(14) && until <= Utc::now() + Duration::minutes(15)
    );
    // A backup code still works while the authenticator is locked.
    assert_eq!(
        mfa.consume_backup_code(user, &backup[0], &client()).await?,
        9
    );

    // Once the lock lapses, the right code is accepted and the count starts over.
    sqlx::query("UPDATE sapiens.mfa_devices SET locked_until = now() - interval '1 second' WHERE user_id = $1")
        .bind(user)
        .execute(fx.pool())
        .await?;
    mfa.verify_code(user, &code_for(&secret, 1)).await?;
    Ok(())
}

#[tokio::test]
async fn mfa_6_7_backup_codes_are_hashed_and_used_once() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    let mfa = &fx.module.mfa_service;
    let (_, backup) = enrol(mfa, user).await?;

    assert_eq!(backup.len(), 10);
    for code in &backup {
        assert_eq!(code.len(), 10, "{code}");
        assert!(
            code.bytes()
                .all(|b| b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ".contains(&b)),
            "{code}"
        );
    }
    // MFA-6: only argon2id hashes, and no plain-text column left to hold a code.
    let rows: Vec<(String, String, i32)> = sqlx::query_as(
        "SELECT code_hash, algorithm_version, code_index FROM sapiens.mfa_backup_codes WHERE user_id = $1 ORDER BY code_index",
    )
    .bind(user)
    .fetch_all(fx.pool())
    .await?;
    assert_eq!(rows.len(), 10);
    for (index, (hash, version, code_index)) in rows.iter().enumerate() {
        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(backup.iter().all(|c| !hash.contains(c.as_str())));
        assert_eq!(version, "argon2id-v1");
        assert_eq!(*code_index, i32::try_from(index).expect("ten") + 1);
    }
    let plain_column: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
         WHERE table_schema = 'sapiens' AND table_name = 'mfa_backup_codes' AND column_name = 'code')",
    )
    .fetch_one(fx.pool())
    .await?;
    assert!(!plain_column);

    // MFA-7: each code once; a typed form with case and hyphens is the same code.
    assert_eq!(
        mfa.consume_backup_code(user, &backup[3], &client()).await?,
        9
    );
    assert!(matches!(
        mfa.consume_backup_code(user, &backup[3], &client()).await,
        Err(MfaError::BackupCodeInvalid)
    ));
    let typed = format!("{}-{}", &backup[4][..5], &backup[4][5..]).to_lowercase();
    assert_eq!(mfa.consume_backup_code(user, &typed, &client()).await?, 8);
    assert!(matches!(
        mfa.consume_backup_code(user, "ZZZZZZZZZZ", &client()).await,
        Err(MfaError::BackupCodeInvalid)
    ));
    assert_eq!(mfa.status(user).await?.backup_codes_remaining, 8);
    Ok(())
}

#[tokio::test]
async fn mfa_8_regenerating_and_turning_off_need_proof() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    let mfa = &fx.module.mfa_service;
    let (secret, old) = enrol(mfa, user).await?;

    assert!(matches!(
        mfa.regenerate_backup_codes(user, &wrong_code(&secret), &client())
            .await,
        Err(MfaError::CodeInvalid)
    ));
    let fresh = mfa
        .regenerate_backup_codes(user, &code_for(&secret, 1), &client())
        .await?;
    assert_eq!(fresh.len(), 10);
    assert!(matches!(
        mfa.consume_backup_code(user, &old[0], &client()).await,
        Err(MfaError::BackupCodeInvalid)
    ));
    assert_eq!(mfa.status(user).await?.backup_codes_remaining, 10);

    assert!(matches!(
        mfa.disable(user, &MfaProof::BackupCode("ZZZZZZZZZZ".into()), &client())
            .await,
        Err(MfaError::BackupCodeInvalid)
    ));
    assert!(
        mfa.is_enrolled(user).await?,
        "a refused proof changes nothing"
    );
    mfa.disable(
        user,
        &MfaProof::BackupCode(fresh[0].as_str().into()),
        &client(),
    )
    .await?;
    assert!(!mfa.is_enrolled(user).await?);
    let status = mfa.status(user).await?;
    assert_eq!(
        status.backup_codes_remaining, 0,
        "turning off revokes the codes"
    );
    let enabled: bool =
        sqlx::query_scalar("SELECT mfa_enabled FROM sapiens.user_settings WHERE user_id = $1")
            .bind(user)
            .fetch_one(fx.pool())
            .await?;
    assert!(!enabled);
    assert!(matches!(
        mfa.disable(user, &MfaProof::Code(code_for(&secret, 1)), &client())
            .await,
        Err(MfaError::NotEnrolled)
    ));

    // Enrolling again works, under the same default name.
    enrol(mfa, user).await?;
    assert!(mfa.is_enrolled(user).await?);
    Ok(())
}

#[tokio::test]
async fn mfa_9_an_enrolled_user_signs_in_in_two_steps_and_the_challenge_is_single_use() -> TestResult
{
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let (secret, backup) = enrol(&fx.module.mfa_service, user).await?;
    let auth = &fx.module.auth_service;

    let LoginOutcome::MfaRequired(challenge) =
        auth.login(&email, PASSWORD, true, &client()).await?
    else {
        panic!("an enrolled user gets a challenge, not tokens");
    };
    assert_eq!(challenge.expires_in, 300);
    let stored: (Option<Uuid>, String, bool) = sqlx::query_as(
        "SELECT device_id, challenge_purpose::text, remember_me FROM sapiens.mfa_sessions WHERE session_hash = $1",
    )
    .bind(crypto::hash_token(&challenge.token))
    .fetch_one(fx.pool())
    .await?;
    assert!(
        stored.0.is_some() && stored.1 == "sign_in" && stored.2,
        "{stored:?}"
    );

    // A wrong password still answers the same refusal as before.
    assert!(matches!(
        auth.login(&email, "Wrong-passw0rd", false, &client()).await,
        Err(AuthError::InvalidCredentials)
    ));

    let refused = auth
        .complete_mfa_login(
            &challenge.token,
            &MfaProof::Code(wrong_code(&secret)),
            &client(),
        )
        .await;
    assert!(matches!(
        refused,
        Err(AuthError::Mfa(MfaError::CodeInvalid))
    ));
    let tokens = auth
        .complete_mfa_login(
            &challenge.token,
            &MfaProof::Code(code_for(&secret, 1)),
            &client(),
        )
        .await?;
    assert!(tokens.access_token.len() > 20 && tokens.refresh_token.len() > 20);
    assert!(
        auth.is_remembered(&tokens.refresh_token).await,
        "the remember-me choice rides the challenge"
    );

    // Single use: the completed challenge opens nothing more.
    let again = auth
        .complete_mfa_login(
            &challenge.token,
            &MfaProof::Code(code_for(&secret, 0)),
            &client(),
        )
        .await;
    assert!(matches!(
        again,
        Err(AuthError::Mfa(MfaError::ChallengeInvalid))
    ));

    // A backup code completes a sign-in too, once.
    let LoginOutcome::MfaRequired(second) = auth.login(&email, PASSWORD, false, &client()).await?
    else {
        panic!("challenged again");
    };
    let tokens = auth
        .complete_mfa_login(
            &second.token,
            &MfaProof::BackupCode(backup[2].clone()),
            &client(),
        )
        .await?;
    assert!(tokens.access_token.len() > 20, "a signed access token");
    assert_eq!(
        fx.module
            .mfa_service
            .status(user)
            .await?
            .backup_codes_remaining,
        9
    );
    Ok(())
}

#[tokio::test]
async fn mfa_9_a_challenge_allows_five_attempts_and_expires() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let (secret, backup) = enrol(&fx.module.mfa_service, user).await?;
    let auth = &fx.module.auth_service;

    let LoginOutcome::MfaRequired(challenge) =
        auth.login(&email, PASSWORD, false, &client()).await?
    else {
        panic!("challenged");
    };
    for attempt in 1..=5 {
        let refused = auth
            .complete_mfa_login(
                &challenge.token,
                &MfaProof::BackupCode("ZZZZZZZZZZ".into()),
                &client(),
            )
            .await;
        assert!(
            matches!(refused, Err(AuthError::Mfa(MfaError::BackupCodeInvalid))),
            "attempt {attempt}"
        );
    }
    // Spent: a right backup code no longer opens it.
    let spent = auth
        .complete_mfa_login(
            &challenge.token,
            &MfaProof::BackupCode(backup[0].clone()),
            &client(),
        )
        .await;
    assert!(matches!(
        spent,
        Err(AuthError::Mfa(MfaError::ChallengeInvalid))
    ));
    let status: String =
        sqlx::query_scalar("SELECT status::text FROM sapiens.mfa_sessions WHERE session_hash = $1")
            .bind(crypto::hash_token(&challenge.token))
            .fetch_one(fx.pool())
            .await?;
    assert_eq!(status, "failed");
    assert_eq!(
        fx.module
            .mfa_service
            .status(user)
            .await?
            .backup_codes_remaining,
        10,
        "the spent challenge used no code"
    );

    // An expired challenge is dead too.
    let LoginOutcome::MfaRequired(late) = auth.login(&email, PASSWORD, false, &client()).await?
    else {
        panic!("challenged");
    };
    sqlx::query("UPDATE sapiens.mfa_sessions SET expires_at = now() - interval '1 second' WHERE session_hash = $1")
        .bind(crypto::hash_token(&late.token))
        .execute(fx.pool())
        .await?;
    let dead = auth
        .complete_mfa_login(
            &late.token,
            &MfaProof::Code(code_for(&secret, 1)),
            &client(),
        )
        .await;
    assert!(matches!(
        dead,
        Err(AuthError::Mfa(MfaError::ChallengeInvalid))
    ));
    // An unknown token answers the same.
    let unknown = auth
        .complete_mfa_login(
            "not-a-token",
            &MfaProof::Code(code_for(&secret, 1)),
            &client(),
        )
        .await;
    assert!(matches!(
        unknown,
        Err(AuthError::Mfa(MfaError::ChallengeInvalid))
    ));
    Ok(())
}

/// A policy that answers one requirement for everyone.
struct Fixed(MfaRequirement);

#[async_trait::async_trait]
impl MfaPolicy for Fixed {
    async fn requirement(
        &self,
        _subject: &MfaSubject<'_>,
    ) -> Result<MfaRequirement, MfaPolicyError> {
        Ok(self.0)
    }
}

#[tokio::test]
async fn mfa_10_a_required_user_past_the_grace_enrols_to_sign_in() -> TestResult {
    let past = Fixed(MfaRequirement::Required {
        grace_until: Some(Utc::now() - Duration::days(1)),
    });
    let fx = fixture_with(Some(Arc::new(past))).await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let auth = &fx.module.auth_service;

    let LoginOutcome::MfaEnrolmentRequired(challenge) =
        auth.login(&email, PASSWORD, false, &client()).await?
    else {
        panic!("past the grace, sign-in waits for enrolment");
    };
    assert_eq!(challenge.expires_in, 600);
    // The enrolment challenge cannot complete a sign-in step.
    let wrong_kind = auth
        .complete_mfa_login(
            &challenge.token,
            &MfaProof::Code("000000".into()),
            &client(),
        )
        .await;
    assert!(matches!(
        wrong_kind,
        Err(AuthError::Mfa(MfaError::ChallengeInvalid))
    ));

    let start = auth
        .start_mfa_enrolment_login(&challenge.token, &client())
        .await?;
    let done = auth
        .complete_mfa_enrolment_login(&challenge.token, &code_for(&start.secret, 0), &client())
        .await?;
    assert!(done.tokens.access_token.len() > 20, "a signed access token");
    assert_eq!(done.backup_codes.len(), 10);
    assert!(fx.module.mfa_service.is_enrolled(user).await?);
    // Enrolled now: the next sign-in is a normal second step.
    assert!(matches!(
        auth.login(&email, PASSWORD, false, &client()).await?,
        LoginOutcome::MfaRequired(_)
    ));
    Ok(())
}

#[tokio::test]
async fn mfa_10_inside_the_grace_or_optional_the_user_signs_in() -> TestResult {
    let until = Utc::now() + Duration::days(30);
    let fx = fixture_with(Some(Arc::new(Fixed(MfaRequirement::Required {
        grace_until: Some(until),
    }))))
    .await?;
    let (_, email) = seed_user(fx.pool()).await?;
    let LoginOutcome::Tokens {
        mfa_enrolment_due, ..
    } = fx
        .module
        .auth_service
        .login(&email, PASSWORD, false, &client())
        .await?
    else {
        panic!("inside the grace, tokens");
    };
    assert_eq!(
        mfa_enrolment_due.map(|d| d.timestamp()),
        Some(until.timestamp())
    );

    let optional = fixture().await?;
    let (_, email) = seed_user(optional.pool()).await?;
    let outcome = optional
        .module
        .auth_service
        .login(&email, PASSWORD, false, &client())
        .await?;
    assert!(matches!(
        outcome,
        LoginOutcome::Tokens {
            mfa_enrolment_due: None,
            ..
        }
    ));
    Ok(())
}

async fn call(
    app: Router,
    method: &str,
    path: &str,
    body: Value,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error + Send + Sync>> {
    let response = app
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("content-type", "application/json")
                .header("x-forwarded-for", "10.9.0.7")
                .body(Body::from(body.to_string()))?,
        )
        .await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

/// Enrol through the self-service routes, checking their answers on the way;
/// answers the secret.
async fn enrol_over_routes(
    mine: Router,
    signed_in: Router,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    // The self-service routes refuse without an authenticated caller.
    let (status, _) = call(mine, "POST", "/mfa/enrolment", json!({})).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, start) = call(
        signed_in.clone(),
        "POST",
        "/mfa/enrolment",
        json!({ "device_name": "Phone" }),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{start}");
    let secret = start["secret"]
        .as_str()
        .expect("the secret is answered")
        .to_string();
    let (status, confirmed) = call(
        signed_in.clone(),
        "POST",
        "/mfa/enrolment/confirm",
        json!({ "code": code_for(&secret, 0) }),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{confirmed}");
    assert_eq!(confirmed["backup_codes"].as_array().map(Vec::len), Some(10));
    let (status, replay) = call(
        signed_in.clone(),
        "POST",
        "/mfa/verify",
        json!({ "code": code_for(&secret, 0) }),
    )
    .await?;
    assert_eq!(
        (status, replay["code"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("MFA_CODE_REPLAYED"))
    );

    Ok(secret)
}

#[tokio::test]
async fn mfa_9_the_routes_answer_the_two_step_sign_in() -> TestResult {
    let fx = fixture().await?;
    let (user, email) = seed_user(fx.pool()).await?;
    let m = &fx.module;
    let public = create_public_auth_routes(PublicAuthState::new(
        m.auth_service.clone(),
        m.signup_policy_service.clone(),
        m.auth_throttle_service.clone(),
        m.device_trust_key_service.clone(),
    ));
    let mine = self_service(m);

    let signed_in = mine
        .clone()
        .layer(Extension(AuthContext::new(user.to_string())));
    let secret = enrol_over_routes(mine, signed_in.clone()).await?;

    // Sign-in: the password answers a challenge and no token.
    let (status, first) = call(
        public.clone(),
        "POST",
        "/login",
        json!({ "email": email, "password": PASSWORD }),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["mfa_required"], json!(true));
    assert!(
        first.get("access_token").is_none() && first.get("refresh_token").is_none(),
        "{first}"
    );
    let token = first["mfa_token"]
        .as_str()
        .expect("a challenge token")
        .to_string();

    let (status, neither) = call(
        public.clone(),
        "POST",
        "/login/mfa",
        json!({ "mfa_token": token }),
    )
    .await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{neither}");
    let (status, tokens) = call(
        public.clone(),
        "POST",
        "/login/mfa",
        json!({ "mfa_token": token, "code": code_for(&secret, 1) }),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{tokens}");
    assert!(
        tokens["access_token"].is_string() && tokens["refresh_token"].is_string(),
        "{tokens}"
    );
    let (status, spent) = call(
        public,
        "POST",
        "/login/mfa",
        json!({ "mfa_token": token, "code": code_for(&secret, 1) }),
    )
    .await?;
    assert_eq!(
        (status, spent["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("MFA_CHALLENGE_INVALID"))
    );

    let (status, state) = call(signed_in, "GET", "/mfa", Value::Null).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        state,
        json!({ "enrolled": true, "enrolment_pending": false, "backup_codes_remaining": 10 })
    );
    Ok(())
}

#[tokio::test]
async fn mfa_10_the_login_route_answers_enrolment_required_with_403() -> TestResult {
    let fx = fixture_with(Some(Arc::new(Fixed(MfaRequirement::Required {
        grace_until: None,
    }))))
    .await?;
    let (_, email) = seed_user(fx.pool()).await?;
    let m = &fx.module;
    let public = create_public_auth_routes(PublicAuthState::new(
        m.auth_service.clone(),
        m.signup_policy_service.clone(),
        m.auth_throttle_service.clone(),
        m.device_trust_key_service.clone(),
    ));
    let (status, body) = call(
        public.clone(),
        "POST",
        "/login",
        json!({ "email": email, "password": PASSWORD }),
    )
    .await?;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], json!("MFA_ENROLMENT_REQUIRED"));
    assert!(body.get("access_token").is_none());
    let token = body["mfa_token"]
        .as_str()
        .expect("an enrolment challenge")
        .to_string();
    let (status, start) = call(
        public.clone(),
        "POST",
        "/login/mfa/enrolment",
        json!({ "mfa_token": token }),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{start}");
    let secret = start["secret"].as_str().expect("a secret").to_string();
    let (status, done) = call(
        public,
        "POST",
        "/login/mfa/enrolment/confirm",
        json!({ "mfa_token": token, "code": code_for(&secret, 0) }),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert!(done["access_token"].is_string());
    assert_eq!(done["backup_codes"].as_array().map(Vec::len), Some(10));
    Ok(())
}

/// Like [`call`], from the client address `ip`.
async fn call_from(
    app: Router,
    ip: &str,
    method: &str,
    path: &str,
    body: Value,
) -> Result<(StatusCode, Value), Box<dyn std::error::Error + Send + Sync>> {
    let response = app
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("content-type", "application/json")
                .header("x-forwarded-for", ip)
                .body(Body::from(body.to_string()))?,
        )
        .await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

/// The self-service router over the module's services.
fn self_service(m: &SapiensModule) -> Router {
    create_mfa_routes(MfaRoutesState::new(
        m.mfa_service.clone(),
        m.auth_throttle_service.clone(),
    ))
}

/// A well-formed backup code no user holds.
const UNKNOWN_BACKUP_CODE: &str = "ABCDE-FGHJK";

#[tokio::test]
async fn mfa_11_self_service_code_checks_are_throttled_per_user() -> TestResult {
    let fx = fixture().await?;
    let (user, _) = seed_user(fx.pool()).await?;
    let signed_in = self_service(&fx.module).layer(Extension(AuthContext::new(user.to_string())));

    // Ten checks in a window are answered on their merits.
    for attempt in 1..=10 {
        let (status, body) = call_from(
            signed_in.clone(),
            &format!("10.9.2.{attempt}"),
            "POST",
            "/mfa/backup-codes/consume",
            json!({ "backup_code": UNKNOWN_BACKUP_CODE }),
        )
        .await?;
        assert_eq!(
            (status, body["code"].as_str()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Some("MFA_BACKUP_CODE_INVALID")
            ),
            "attempt {attempt}"
        );
    }
    // The eleventh is refused before any code is checked, from any address and on
    // every route that checks a code: the budget is the user's.
    for (path, body) in [
        (
            "/mfa/backup-codes/consume",
            json!({ "backup_code": UNKNOWN_BACKUP_CODE }),
        ),
        ("/mfa/verify", json!({ "code": "123456" })),
        (
            "/mfa/disable",
            json!({ "backup_code": UNKNOWN_BACKUP_CODE }),
        ),
        ("/mfa/backup-codes/regenerate", json!({ "code": "123456" })),
        ("/mfa/enrolment/confirm", json!({ "code": "123456" })),
    ] {
        let (status, answer) = call_from(signed_in.clone(), "10.9.3.1", "POST", path, body).await?;
        assert_eq!(
            (status, answer["code"].as_str()),
            (StatusCode::TOO_MANY_REQUESTS, Some("MFA_TOO_MANY_ATTEMPTS")),
            "{path}: {answer}"
        );
    }

    // Another user is not held by this one's budget.
    let (other, _) = seed_user(fx.pool()).await?;
    let theirs = self_service(&fx.module).layer(Extension(AuthContext::new(other.to_string())));
    let (status, _) = call_from(
        theirs,
        "10.9.3.2",
        "POST",
        "/mfa/backup-codes/consume",
        json!({ "backup_code": UNKNOWN_BACKUP_CODE }),
    )
    .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    Ok(())
}

#[tokio::test]
async fn mfa_11_self_service_code_checks_are_throttled_per_client_address() -> TestResult {
    let fx = fixture().await?;
    // Sixty checks from one address in a window are answered; seven users making
    // nine each (each under their own budget) pass sixty, so the address is refused.
    let mut refused = 0;
    let mut answered = 0;
    for _ in 0..7 {
        let (user, _) = seed_user(fx.pool()).await?;
        let signed_in =
            self_service(&fx.module).layer(Extension(AuthContext::new(user.to_string())));
        for _ in 0..9 {
            let (status, body) = call_from(
                signed_in.clone(),
                "10.9.4.1",
                "POST",
                "/mfa/backup-codes/consume",
                json!({ "backup_code": UNKNOWN_BACKUP_CODE }),
            )
            .await?;
            match status {
                StatusCode::UNPROCESSABLE_ENTITY => answered += 1,
                StatusCode::TOO_MANY_REQUESTS => {
                    assert_eq!(body["code"], json!("MFA_TOO_MANY_ATTEMPTS"));
                    refused += 1;
                }
                other => panic!("unexpected {other}: {body}"),
            }
        }
    }
    assert_eq!((answered, refused), (60, 3));

    // Another address is not held by this one's budget.
    let (user, _) = seed_user(fx.pool()).await?;
    let signed_in = self_service(&fx.module).layer(Extension(AuthContext::new(user.to_string())));
    let (status, _) = call_from(
        signed_in,
        "10.9.4.2",
        "POST",
        "/mfa/backup-codes/consume",
        json!({ "backup_code": UNKNOWN_BACKUP_CODE }),
    )
    .await?;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    Ok(())
}
