//! The two-factor migration (`20261206120000_mfa_totp_two_factor`), down and up
//! again, on a database holding rows of both shapes.
//!
//! Down: rows the earlier shape cannot hold are removed and every backup code is
//! revoked; the columns and constraints of the earlier shape come back. Up: what
//! the earlier releases stored unsafely is removed (plain-text backup codes and
//! seeds), unusable TOTP devices are retired, and the new columns come back.

use backbone_testing::TestDb;
use sqlx::PgPool;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

const UP: &str = include_str!("../migrations/20261206120000_mfa_totp_two_factor.up.sql");
const DOWN: &str = include_str!("../migrations/20261206120000_mfa_totp_two_factor.down.sql");

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

async fn column_exists(pool: &PgPool, table: &str, column: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
         WHERE table_schema = 'sapiens' AND table_name = $1 AND column_name = $2)",
    )
    .bind(table)
    .bind(column)
    .fetch_one(pool)
    .await
}

async fn nullable(pool: &PgPool, table: &str, column: &str) -> Result<bool, sqlx::Error> {
    let answer: String = sqlx::query_scalar(
        "SELECT is_nullable FROM information_schema.columns \
         WHERE table_schema = 'sapiens' AND table_name = $1 AND column_name = $2",
    )
    .bind(table)
    .bind(column)
    .fetch_one(pool)
    .await?;
    Ok(answer == "YES")
}

async fn constraint_def(pool: &PgPool, name: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT pg_get_constraintdef(oid) FROM pg_constraint WHERE conname = $1")
        .bind(name)
        .fetch_optional(pool)
        .await
}

async fn seed_user(pool: &PgPool) -> Result<Uuid, sqlx::Error> {
    let tag = Uuid::new_v4().simple().to_string();
    sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash) VALUES ($1, $2, 'x') RETURNING id",
    )
    .bind(format!("mig{}", &tag[..12]))
    .bind(format!("mig-{tag}@example.org"))
    .fetch_one(pool)
    .await
}

/// Rows only the new shape can hold; answers the device holding a sealed seed.
async fn seed_new_shape(
    pool: &PgPool,
    user: Uuid,
) -> Result<Uuid, Box<dyn std::error::Error + Send + Sync>> {
    // ── The new shape, with rows only it can hold ─────────────────────────────
    assert!(column_exists(pool, "mfa_devices", "totp_last_used_step").await?);
    assert!(!column_exists(pool, "mfa_backup_codes", "code").await?);
    assert!(nullable(pool, "mfa_sessions", "device_id").await?);
    let device: Uuid = sqlx::query_scalar(
        "INSERT INTO sapiens.mfa_devices (user_id, device_type, device_name, secret, enrollment_ip, verified_at, totp_last_used_step) \
         VALUES ($1, 'totp', 'Phone', 'k1:c2VhbGVkLXNlZWQtYnl0ZXM=', '10.0.0.1', now(), 41152263) RETURNING id",
    )
    .bind(user)
    .fetch_one(pool)
    .await?;
    sqlx::query(
        "INSERT INTO sapiens.mfa_backup_codes (user_id, device_id, batch_id, code_hash, code_index, generation_ip, algorithm_version, expires_at) \
         VALUES ($1, $2, gen_random_uuid(), $3, 1, '10.0.0.1', 'argon2id-v1', now() + interval '1 day')",
    )
    .bind(user)
    .bind(device)
    .bind(format!("$argon2id$v=19$m=19456,t=2,p=1${}${}", "s".repeat(22), "h".repeat(43)))
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO sapiens.mfa_sessions (user_id, device_id, challenge_purpose, session_token, session_hash, \
           primary_authentication_method, mfa_required, verification_method, verification_initiated_at, ip_address, \
           expires_at, initiation_time_ms, status) \
         VALUES ($1, NULL, 'enrolment', $2, $3, 'password', TRUE, 'totp', now(), '10.0.0.1', now() + interval '10 minutes', 0, 'pending_verification')",
    )
    .bind(user)
    .bind(Uuid::new_v4().to_string())
    .bind("a".repeat(64))
    .execute(pool)
    .await?;

    Ok(device)
}

/// Run the down step and check the earlier shape came back.
async fn go_down(pool: &PgPool) -> TestResult {
    // ── Down ──────────────────────────────────────────────────────────────────
    sqlx::raw_sql(DOWN).execute(pool).await?;
    assert!(!column_exists(pool, "mfa_devices", "totp_last_used_step").await?);
    assert!(column_exists(pool, "mfa_backup_codes", "code").await?);
    assert!(!nullable(pool, "mfa_backup_codes", "code").await?);
    assert!(!nullable(pool, "mfa_sessions", "device_id").await?);
    assert!(!column_exists(pool, "mfa_sessions", "challenge_purpose").await?);
    assert!(!column_exists(pool, "mfa_sessions", "remember_me").await?);
    let purpose_type: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'mfa_challenge_purpose')",
    )
    .fetch_one(pool)
    .await?;
    assert!(!purpose_type);
    assert_eq!(
        constraint_def(pool, "ck_mfa_backup_codes_code_hash_max_length__max_length")
            .await?
            .as_deref(),
        Some("CHECK ((char_length(code_hash) <= 64))")
    );
    assert!(
        constraint_def(pool, "ck_mfa_backup_codes_code_max_length__max_length")
            .await?
            .is_some()
    );
    assert!(
        constraint_def(pool, "ck_mfa_sessions_device_id_required__required")
            .await?
            .is_some()
    );
    let leftovers: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM sapiens.mfa_backup_codes), (SELECT count(*) FROM sapiens.mfa_sessions)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(
        leftovers,
        (0, 0),
        "rows the earlier shape cannot hold are gone"
    );

    Ok(())
}

/// Rows as the earlier releases wrote them; answers the old device.
async fn seed_old_rows(
    pool: &PgPool,
    user: Uuid,
) -> Result<Uuid, Box<dyn std::error::Error + Send + Sync>> {
    // ── Rows as the earlier releases wrote them ───────────────────────────────
    let old_device: Uuid = sqlx::query_scalar(
        "INSERT INTO sapiens.mfa_devices (user_id, device_type, device_name, totp_secret, secret, enrollment_ip, verified_at) \
         VALUES ($1, 'totp', 'Old phone', 'JBSWY3DPEHPK3PXP', 'JBSWY3DPEHPK3PXPJBSW', '10.0.0.2', now()) RETURNING id",
    )
    .bind(user)
    .fetch_one(pool)
    .await?;
    sqlx::query(
        "INSERT INTO sapiens.mfa_backup_codes (user_id, device_id, batch_id, code, code_hash, code_index, generation_ip, expires_at) \
         VALUES ($1, $2, gen_random_uuid(), '1234567890', $3, 1, '10.0.0.2', now() + interval '1 day')",
    )
    .bind(user)
    .bind(old_device)
    .bind("b".repeat(64))
    .execute(pool)
    .await?;
    sqlx::query("INSERT INTO sapiens.user_settings (user_id, mfa_enabled) VALUES ($1, TRUE)")
        .bind(user)
        .execute(pool)
        .await?;

    Ok(old_device)
}

/// Run the up step and check what it removed, retired and added.
async fn go_up(pool: &PgPool, device: Uuid, old_device: Uuid, user: Uuid) -> TestResult {
    // ── Up again ──────────────────────────────────────────────────────────────
    sqlx::raw_sql(UP).execute(pool).await?;
    assert!(column_exists(pool, "mfa_devices", "totp_last_used_step").await?);
    assert!(
        !column_exists(pool, "mfa_backup_codes", "code").await?,
        "the plain-text codes are dropped"
    );
    assert!(nullable(pool, "mfa_sessions", "device_id").await?);
    assert!(column_exists(pool, "mfa_sessions", "challenge_purpose").await?);
    assert_eq!(
        constraint_def(pool, "ck_mfa_backup_codes_code_hash_max_length__max_length")
            .await?
            .as_deref(),
        Some("CHECK ((char_length(code_hash) <= 255))")
    );
    assert!(
        constraint_def(pool, "ck_mfa_sessions_device_id_required__required")
            .await?
            .is_none()
    );
    let revoked: (bool, Option<String>) = sqlx::query_as(
        "SELECT is_revoked, revocation_reason FROM sapiens.mfa_backup_codes WHERE device_id = $1",
    )
    .bind(old_device)
    .fetch_one(pool)
    .await?;
    assert_eq!(
        revoked,
        (true, Some("stored without a salted hash".to_string()))
    );
    let retired: (String, Option<String>, bool, String) = sqlx::query_as(
        "SELECT status::text, totp_secret, (metadata->>'deleted_at') IS NOT NULL, device_name FROM sapiens.mfa_devices WHERE id = $1",
    )
    .bind(old_device)
    .fetch_one(pool)
    .await?;
    assert_eq!(
        (retired.0.as_str(), retired.1.as_deref(), retired.2),
        ("inactive", None, true),
        "an unsealed TOTP device is retired and its plain seed cleared"
    );
    assert!(
        retired.3.starts_with("Old phone (retired "),
        "a retired device frees its name: {}",
        retired.3
    );
    let sealed_kept: (String, bool) =
        sqlx::query_as("SELECT status::text, (metadata->>'deleted_at') IS NULL FROM sapiens.mfa_devices WHERE id = $1")
            .bind(device)
            .fetch_one(pool)
            .await?;
    assert_eq!(
        sealed_kept,
        ("active".to_string(), true),
        "a device holding a sealed seed is kept"
    );
    let enabled: bool =
        sqlx::query_scalar("SELECT mfa_enabled FROM sapiens.user_settings WHERE user_id = $1")
            .bind(user)
            .fetch_one(pool)
            .await?;
    assert!(
        enabled,
        "the user still holds a confirmed device with a sealed seed"
    );
    let unique_index: bool = sqlx::query_scalar(
        "SELECT to_regclass('sapiens.uq_mfa_devices_one_confirmed_totp') IS NOT NULL",
    )
    .fetch_one(pool)
    .await?;
    assert!(unique_index);

    Ok(())
}

#[tokio::test]
async fn the_two_factor_migration_goes_down_and_up_again() -> TestResult {
    let db = DB.fresh().await?;
    let pool = db.pool();
    let user = seed_user(pool).await?;
    let device = seed_new_shape(pool, user).await?;
    go_down(pool).await?;
    let old_device = seed_old_rows(pool, user).await?;
    go_up(pool, device, old_device, user).await?;
    // The up step is idempotent.
    sqlx::raw_sql(UP).execute(pool).await?;
    Ok(())
}

#[tokio::test]
async fn up_clears_mfa_enabled_for_users_left_without_a_confirmed_device() -> TestResult {
    let db = DB.fresh().await?;
    let pool = db.pool();
    sqlx::raw_sql(DOWN).execute(pool).await?;
    let user = seed_user(pool).await?;
    sqlx::query(
        "INSERT INTO sapiens.mfa_devices (user_id, device_type, device_name, secret, enrollment_ip, verified_at) \
         VALUES ($1, 'totp', 'Old phone', 'not-a-sealed-seed-at-all', '10.0.0.3', now())",
    )
    .bind(user)
    .execute(pool)
    .await?;
    sqlx::query("INSERT INTO sapiens.user_settings (user_id, mfa_enabled) VALUES ($1, TRUE)")
        .bind(user)
        .execute(pool)
        .await?;
    sqlx::raw_sql(UP).execute(pool).await?;
    let enabled: bool =
        sqlx::query_scalar("SELECT mfa_enabled FROM sapiens.user_settings WHERE user_id = $1")
            .bind(user)
            .fetch_one(pool)
            .await?;
    assert!(
        !enabled,
        "a user whose only device was retired is not left marked enrolled"
    );
    Ok(())
}
