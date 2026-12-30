//! The migration that records why a session ended (`20261230193801_session_end_reason`),
//! down and up again, on a database holding live, ended and rotated sessions.

use backbone_testing::TestDb;
use sqlx::PgPool;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

const UP: &str = include_str!("../migrations/20261230193801_session_end_reason.up.sql");
const DOWN: &str = include_str!("../migrations/20261230193801_session_end_reason.down.sql");

type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;
type SessionState = (Uuid, String, bool, Option<Uuid>);

/// Whether the column, the type and the constraint exist.
async fn shape(pool: &PgPool) -> Result<(bool, bool, bool), sqlx::Error> {
    sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema = 'sapiens' \
                        AND table_name = 'sessions' AND column_name = 'end_reason'), \
                EXISTS (SELECT 1 FROM pg_type WHERE typname = 'session_end_reason'), \
                EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_sessions_end_reason_only_when_ended')",
    )
    .fetch_one(pool)
    .await
}

async fn states(pool: &PgPool) -> Result<Vec<SessionState>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, status::text, revoked_at IS NULL, replaced_by FROM sapiens.sessions ORDER BY id",
    )
    .fetch_all(pool)
    .await
}

async fn insert(pool: &PgPool, user: Uuid, reason: Option<&str>) -> Result<(), sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sapiens.sessions (id, user_id, token_hash, expires_at, family_id, status, revoked_at, end_reason) \
         VALUES ($1, $2, $3, now() + interval '1 day', $1, \
                 CASE WHEN $4::text IS NULL THEN 'active' ELSE 'revoked' END::session_status, \
                 CASE WHEN $4::text IS NULL THEN NULL ELSE now() END, $4::text::session_end_reason)",
    )
    .bind(id)
    .bind(user)
    .bind(id.simple().to_string().repeat(2))
    .bind(reason)
    .execute(pool)
    .await
    .map(drop)
}

#[tokio::test]
async fn down_and_up_keep_every_session_as_it_was() -> TestResult {
    let db = DB.fresh().await?;
    let pool = db.pool();
    let user: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash) VALUES ('migrates', 'm@example.org', 'x') RETURNING id",
    )
    .fetch_one(pool)
    .await?;
    for reason in [None, Some("rotated"), Some("signed_out")] {
        insert(pool, user, reason).await?;
    }
    let before = states(pool).await?;
    assert_eq!(shape(pool).await?, (true, true, true));

    sqlx::raw_sql(DOWN).execute(pool).await?;
    assert_eq!(shape(pool).await?, (false, false, false));
    assert_eq!(states(pool).await?, before);

    // Twice: a host that re-runs it must not fail.
    sqlx::raw_sql(UP).execute(pool).await?;
    sqlx::raw_sql(UP).execute(pool).await?;
    assert_eq!(shape(pool).await?, (true, true, true));
    assert_eq!(states(pool).await?, before);
    let recorded: i64 = sqlx::query_scalar("SELECT count(end_reason) FROM sapiens.sessions")
        .fetch_one(pool)
        .await?;
    assert_eq!(recorded, 0, "sessions ended earlier have no known reason");
    Ok(())
}

#[tokio::test]
async fn a_live_session_takes_no_reason() -> TestResult {
    let db = DB.fresh().await?;
    let pool = db.pool();
    let user: Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash) VALUES ('liveone', 'l@example.org', 'x') RETURNING id",
    )
    .fetch_one(pool)
    .await?;
    insert(pool, user, None).await?;
    let refused = sqlx::query("UPDATE sapiens.sessions SET end_reason = 'expired'")
        .execute(pool)
        .await;
    assert!(refused.is_err());
    Ok(())
}
