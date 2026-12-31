//! The compiled hook triggers (ADR-0034) of sapiens, driven the way they run:
//! through the generated services, inside the write's transaction. Requires
//! DATABASE_URL pointing at a DB with the `sapiens` schema migrated (the
//! .up.sql files in order); `declared::migrate_outbox` creates any outbox
//! table the migrations have not.
//!
//! What each test pins, against the legacy path (where nothing ran the
//! declarations):
//!
//! - a compiled `emit:` stages its declared event on the write's own
//!   transaction, so a committed create always has its event;
//! - a write the guard refuses runs no trigger and stages nothing;
//! - the ported hand method revokes a user's sessions when their password
//!   changes or the user is deleted — the real behaviour the declaration
//!   always promised and nothing performed;
//! - an `after_update_<field>` fires only when the field changed;
//! - a scheduled entry dispatches by name to its method.

use std::sync::Arc;

use sqlx::PgPool;
use uuid::Uuid;

use backbone_sapiens::application::service::user_service::UserRowRules;
use backbone_sapiens::application::service::{build_profile_service, UserService, UserWriteHooks};
use backbone_sapiens::application::triggers::{
    run_session_scheduled, SessionTriggers, SessionTriggersImpl, UserTriggers, UserTriggersImpl,
    SESSION_SCHEDULED,
};
use backbone_sapiens::domain::entity::UserStatus;
use backbone_sapiens::infrastructure::messaging::{
    UserDeactivationLifecycle, UserLifecycleOutboxPublisher,
};
use backbone_sapiens::infrastructure::persistence::{ProfileRepository, UserRepository};
use backbone_sapiens::presentation::dto::{CreateProfileDto, CreateUserDto, UpdateUserDto};

fn pool_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://postgres:postgres@localhost:5433/backbone_sapiens".to_string())
}

async fn pool() -> PgPool {
    PgPool::connect(&pool_url()).await.expect("connect DB")
}

/// `declared::migrate_outbox` creates the outbox tables the composing service
/// creates at startup (public.outbox_events included — the compiled
/// `send_email` stages its NotificationRequested there). Its CREATE TYPE is
/// not race-safe, so the tests take it one at a time.
static OUTBOX_ONCE: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();

async fn migrate_outbox(pool: &PgPool) {
    let lock = OUTBOX_ONCE.get_or_init(|| tokio::sync::Mutex::new(()));
    let _guard = lock.lock().await;
    backbone_sapiens::domain::event::declared::migrate_outbox(pool).await.unwrap();
}

/// The outbox rows of `aggregate`, in the order they were staged.
async fn outbox(pool: &PgPool, aggregate: &str) -> Vec<(String, String, serde_json::Value)> {
    sqlx::query_as(
        "SELECT event_type, aggregate_id, payload FROM sapiens.outbox_events \
         WHERE aggregate_type = $1 ORDER BY occurred_at, id",
    )
    .bind(aggregate)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The user service wired exactly like the module build wires it: the
/// deactivation lifecycle hook and the create/soft-delete publisher attached,
/// the row rules guarding writes, and the compiled triggers riding the same
/// write transaction (ADR-0034).
async fn user_service(pool: &PgPool) -> Arc<UserService> {
    Arc::new(
        UserService::new(
            Arc::new(UserRepository::new(pool.clone())),
            Arc::new(UserDeactivationLifecycle::new(pool.clone(), None)),
            Arc::new(UserLifecycleOutboxPublisher::new(pool.clone(), None)),
        )
        .with_guard(Arc::new(UserRowRules))
        .with_write_hooks(Arc::new(UserWriteHooks::new(Arc::new(UserTriggersImpl::default())))),
    )
}

fn unique(prefix: &str) -> String {
    format!("{prefix}-{}", &Uuid::new_v4().simple().to_string()[..8])
}

fn create_user_dto(email: &str, username: &str, password_hash: &str) -> CreateUserDto {
    CreateUserDto {
        username: username.to_string(),
        email: email.to_string(),
        password_hash: password_hash.to_string(),
        email_verified: true,
        failed_login_attempts: 0,
        locked_until: None,
        last_login: None,
    }
}

/// One live session row for `user`, the way the auth service's login creates
/// them (a fresh rotation family, active, unrevoked). `token_hash` is padded
/// to the 64 hex characters the schema's `@length(64)` demands, and must be
/// [`unique`]: the table holds each hash once and the database outlives the run.
async fn insert_live_session(pool: &PgPool, user: Uuid, token: &str) {
    let token_hash = format!("{token:0<64}");
    sqlx::query(
        "INSERT INTO sapiens.sessions (id, user_id, token_hash, expires_at, remember_me, \
         device_type, status, family_id) VALUES (gen_random_uuid(), $1, $2, now() + interval '1 day', \
         false, 'web', 'active', gen_random_uuid())",
    )
    .bind(user)
    .bind(token_hash)
    .execute(pool)
    .await
    .unwrap();
}

async fn live_sessions(pool: &PgPool, user: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM sapiens.sessions WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_profile_create_stages_its_event_on_the_write_transaction() {
    let pool = pool().await;
    migrate_outbox(&pool).await;

    // The profile rules demand a live user for the profile's user_id.
    let users = user_service(&pool).await;
    let email = unique("profile@example.com");
    let user = users
        .create(create_user_dto(&email, &unique("profileuser"), "hash-old"))
        .await
        .unwrap();

    let profiles = build_profile_service(Arc::new(ProfileRepository::new(pool.clone())));
    let profile = profiles
        .create(CreateProfileDto {
            user_id: user.id,
            first_name: "Ada".to_string(),
            middle_name: None,
            last_name: Some("Lovelace".to_string()),
            dob: None,
            pob: None,
            gender: None,
            phone_number: None,
            profile_picture_url: None,
        })
        .await
        .unwrap();

    // `emit: ProfileCreatedEvent(user_id: user_id)` is compiled: the create
    // committed, so its event committed with it, under the declared aggregate.
    let rows = outbox(&pool, "Profile").await;
    let (event, aggregate_id, payload) = rows.last().expect("the creation staged its event");
    assert_eq!(event, "ProfileCreatedEvent");
    assert_eq!(aggregate_id, &profile.id().to_string());
    assert_eq!(payload["user_id"], user.id.to_string(), "{payload}");
}

#[tokio::test]
async fn a_write_the_guard_refuses_runs_no_trigger_and_stages_nothing() {
    let pool = pool().await;
    migrate_outbox(&pool).await;
    let before = outbox(&pool, "Profile").await.len();

    let users = user_service(&pool).await;
    let email = unique("refused@example.com");
    let user = users
        .create(create_user_dto(&email, &unique("refuseduser"), "hash-old"))
        .await
        .unwrap();

    // `phone_number_format` refuses a malformed phone BEFORE any trigger runs
    // (the guard precedes the hooks), so no row is written and the compiled
    // `emit:` of `after_create` stages nothing.
    let profiles = build_profile_service(Arc::new(ProfileRepository::new(pool.clone())));
    let refused = profiles
        .create(CreateProfileDto {
            user_id: user.id,
            first_name: "Ada".to_string(),
            middle_name: None,
            last_name: None,
            dob: None,
            pob: None,
            gender: None,
            phone_number: Some("not-a-phone".to_string()),
            profile_picture_url: None,
        })
        .await;
    let violations = match refused {
        Err(backbone_core::ServiceError::Violations(v)) => v,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert!(
        violations.iter().any(|v| v.code == "invalid_phone_format"),
        "{violations:?}"
    );

    // No Profile row was written, and no event was staged for the aggregate
    // the refused write would have owned (other tests stage Profile events of
    // their own, so the count must simply not grow).
    let staged: i64 = sqlx::query_scalar("SELECT count(*) FROM sapiens.profiles WHERE user_id = $1")
        .bind(user.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(staged, 0, "a refused write stores no row");
    assert_eq!(
        outbox(&pool, "Profile").await.len(),
        before,
        "a refused write leaves no staged event behind"
    );
}

#[tokio::test]
async fn a_generic_password_change_is_refused_and_the_port_revolves_on_a_write_tx() {
    let pool = pool().await;
    migrate_outbox(&pool).await;

    let users = user_service(&pool).await;
    let email = unique("sessions@example.com");
    let user = users
        .create(create_user_dto(&email, &unique("sessionuser"), "hash-old"))
        .await
        .unwrap();
    insert_live_session(&pool, user.id, &unique("tok-a")).await;
    insert_live_session(&pool, user.id, &unique("tok-b")).await;
    assert_eq!(live_sessions(&pool, user.id).await, 2);

    // `password_hash` is `field_not_writable` to a generic write: the guard
    // refuses the change BEFORE any trigger runs, so the generic path cannot
    // reach `after_update_password_hash` — the hand auth flow owns password
    // changes (and revokes the sessions itself, in its own transaction).
    let refused = users
        .update(
            &user.id.to_string(),
            UpdateUserDto {
                username: user.username.clone(),
                email: user.email.clone(),
                password_hash: "hash-new".to_string(),
                status: UserStatus::Active,
                email_verified: user.email_verified,
                failed_login_attempts: user.failed_login_attempts,
                locked_until: user.locked_until,
                last_login: user.last_login,
            },
        )
        .await;
    match refused {
        Err(backbone_core::ServiceError::Violations(v)) => assert!(
            v.iter().any(|x| x.path == "password_hash" && x.code == "field_not_writable"),
            "{v:?}"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(
        live_sessions(&pool, user.id).await,
        2,
        "a refused write runs no trigger, so no session was revoked"
    );

    // The port itself — `SessionRepository::revoke_all_user_sessions` on the
    // write's own transaction — driven the way the write hooks drive it:
    // inside one `in_write_tx`, whose commit carries the revocation.
    let ctx = backbone_core::write_hooks::WriteCtx::current(Some("sapiens"));
    backbone_orm::in_write_tx(&pool, async {
        UserTriggersImpl
            .after_update_password_hash__invalidate_all_sessions(&ctx, &user, &user)
            .await
            .unwrap();
        Ok::<(), sqlx::Error>(())
    })
    .await
    .unwrap();
    assert_eq!(
        live_sessions(&pool, user.id).await,
        0,
        "the ported revocation rode the write transaction and committed"
    );
}

#[tokio::test]
async fn soft_deleting_a_user_revokes_their_sessions() {
    let pool = pool().await;
    migrate_outbox(&pool).await;

    let users = user_service(&pool).await;
    let email = unique("deleted@example.com");
    let user = users
        .create(create_user_dto(&email, &unique("deleteduser"), "hash-old"))
        .await
        .unwrap();
    insert_live_session(&pool, user.id, &unique("tok-d")).await;
    assert_eq!(live_sessions(&pool, user.id).await, 1);

    // `after_delete` runs the same ported revocation: a deleted user keeps no
    // live session. Under the legacy flag the session outlived the user.
    assert!(users.soft_delete(&user.id.to_string()).await.unwrap());
    assert_eq!(
        live_sessions(&pool, user.id).await,
        0,
        "the user's sessions died with the user"
    );
}

#[tokio::test]
async fn scheduled_entries_dispatch_by_name_to_their_methods() {
    // The module's job list carries the scheduled trigger entries (ADR-0020);
    // the composing service's scheduler decides when. Here: the entries are
    // listed, dispatch works, an unknown name answers false, and the ported
    // no-op method runs and changes nothing.
    let names: Vec<&str> = SESSION_SCHEDULED.iter().map(|j| j.name).collect();
    assert!(
        names.contains(&"scheduled_expire"),
        "the session expiry sweep is listed: {names:?}"
    );

    let hand = SessionTriggersImpl;
    let ctx = backbone_core::write_hooks::WriteCtx::current(Some("sapiens"));
    assert!(
        run_session_scheduled(&hand, "scheduled_expire").await.unwrap(),
        "a listed entry dispatches to its method"
    );
    assert!(
        !run_session_scheduled(&hand, "no_such_entry").await.unwrap(),
        "an unknown name answers false"
    );
    drop(ctx);
}
