//! UserDeactivated transaction probes — the deactivation event rides the write's
//! own transaction. Requires DATABASE_URL pointing at a DB with the `sapiens`
//! schema migrated (the .up.sql files in order). The connecting user needs
//! INSERT/UPDATE on users and INSERT on sapiens.outbox_events.
//!
//! DLP-1 a deactivation through the generic service stages exactly ONE
//!      `sapiens.outbox_events` row (`UserDeactivated`, aggregate `User`, nil
//!      company sentinel, payload = the serialized domain event), and a second
//!      deactivation of the already-inactive user does not re-fire it.
//! DLP-2 the staged row is IN the write's transaction: while the write is open
//!      it is invisible to another connection, and it appears only when that
//!      write commits.
//! DLP-3 a write that rolls back AFTER the hook ran leaves NO outbox row and no
//!      status change — the event can never survive the write it describes.
//! DLP-4 the hook still emits when no write transaction is active (a
//!      hand-written service running the hook outside the generic path): the
//!      fallback stages and commits the row in a transaction of its own.

use std::collections::HashMap;
use std::sync::Arc;

use sqlx::PgPool;
use uuid::Uuid;

use backbone_core::ServiceLifecycle;
use backbone_sapiens::application::service::user_service::UserRowRules;
use backbone_sapiens::application::service::UserService;
use backbone_sapiens::infrastructure::messaging::{
    UserDeactivationLifecycle, UserLifecycleOutboxPublisher,
};
use backbone_sapiens::infrastructure::persistence::UserRepository;
use backbone_sapiens::presentation::dto::CreateUserDto;

fn d(s: &str) -> String {
    format!("{}-{}", s, &Uuid::new_v4().simple().to_string()[..8])
}

async fn pool() -> PgPool {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgresql://postgres:postgres@localhost:5433/backbone_sapiens".to_string()
    });
    PgPool::connect(&url).await.expect("connect DB")
}

/// The user service wired exactly like the module build wires it: the
/// deactivation lifecycle hook and the create/soft-delete publisher attached,
/// the entity's row rules guarding writes, no in-process bus (the bus publish
/// then drops silently — staging still happens).
async fn user_service(pool: &PgPool) -> Arc<UserService> {
    Arc::new(
        UserService::new(
            Arc::new(UserRepository::new(pool.clone())),
            Arc::new(UserDeactivationLifecycle::new(pool.clone(), None)),
            Arc::new(UserLifecycleOutboxPublisher::new(pool.clone(), None)),
        )
        .with_guard(Arc::new(UserRowRules)),
    )
}

fn create_user_dto(email: &str, username: &str) -> CreateUserDto {
    CreateUserDto {
        username: username.to_string(),
        email: email.to_string(),
        password_hash: d("argon2idph").repeat(6),
        email_verified: false,
        failed_login_attempts: 0,
        locked_until: None,
        last_login: None,
    }
}

/// Create a user through the service and walk it to `Active` — created users
/// are `PendingVerification`, and the status machine only allows
/// pending_verification → active → inactive, so the deactivation probes always
/// start from a user the machine may deactivate. Status moves through its
/// verbs (`as_transition`), as the mounted routes do.
async fn active_user(service: &UserService) -> Uuid {
    let user = service
        .create(create_user_dto(&d("dlp@example.com"), &d("dlp").repeat(2)))
        .await
        .expect("create user");
    let mut fields = HashMap::new();
    fields.insert("status".to_string(), serde_json::json!("active"));
    backbone_core::write_guard::as_transition(
        "activate",
        service.partial_update(&user.id.to_string(), fields),
    )
    .await
    .expect("activate user")
    .expect("activated row");
    user.id
}

/// Deactivate through the generic service the way the mounted
/// `POST /users/:id/transitions/deactivate` verb does.
async fn deactivate(
    service: &UserService,
    id: &Uuid,
) -> backbone_core::ServiceResult<Option<backbone_sapiens::domain::entity::User>> {
    let mut fields = HashMap::new();
    fields.insert("status".to_string(), serde_json::json!("inactive"));
    backbone_core::write_guard::as_transition(
        "deactivate",
        service.partial_update(&id.to_string(), fields),
    )
    .await
}

async fn deactivated_rows(pool: &PgPool, id: Uuid) -> i64 {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sapiens.outbox_events \
         WHERE aggregate_id = $1 AND event_type = 'UserDeactivated'",
    )
    .bind(id.to_string())
    .fetch_one(pool)
    .await
    .expect("count deactivation rows");
    n
}

async fn status_of(pool: &PgPool, id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT status::text FROM public.users WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .expect("read user status")
}

#[tokio::test]
async fn dlp1_deactivation_through_the_service_stages_one_row() {
    let pool = pool().await;
    let service = user_service(&pool).await;
    let user = active_user(&service).await;

    deactivate(&service, &user).await.expect("deactivate user");

    assert_eq!(
        status_of(&pool, user).await.as_deref(),
        Some("inactive"),
        "the user write itself landed"
    );
    assert_eq!(
        deactivated_rows(&pool, user).await,
        1,
        "one UserDeactivated outbox row per deactivation"
    );

    let (aggregate_type, company_id, payload_event, payload_user): (
        String,
        uuid::Uuid,
        String,
        String,
    ) = sqlx::query_as(
        "SELECT aggregate_type, company_id, payload->>'event_type', payload->>'user_id' \
         FROM sapiens.outbox_events \
         WHERE aggregate_id = $1 AND event_type = 'UserDeactivated'",
    )
    .bind(user.to_string())
    .fetch_one(&pool)
    .await
    .expect("fetch outbox row");
    assert_eq!(aggregate_type, "User");
    assert_eq!(
        company_id,
        uuid::Uuid::nil(),
        "user events are platform-level: the nil company sentinel"
    );
    assert_eq!(
        payload_event, "Deactivated",
        "payload is the serialized domain event"
    );
    assert_eq!(payload_user, user.to_string());

    // Deactivating an already-inactive user must not re-fire the event.
    deactivate(&service, &user).await.expect("re-deactivate");
    assert_eq!(
        deactivated_rows(&pool, user).await,
        1,
        "a mark can never fire twice"
    );
}

#[tokio::test]
async fn dlp2_the_staged_row_is_invisible_until_the_write_commits() {
    let pool = pool().await;
    let service = user_service(&pool).await;
    let user = active_user(&service).await;

    // A hand-written verb's shape: one write transaction around the generic
    // update, which joins it as a savepoint (backbone-core's `atomically`).
    let outcome: Result<(), sqlx::Error> = backbone_orm::in_write_tx(&pool, async {
        deactivate(&service, &user)
            .await
            .expect("deactivate inside the write");
        // The count runs on a connection of its own: a row staged in THIS
        // transaction is not visible to it until the write commits.
        assert_eq!(
            deactivated_rows(&pool, user).await,
            0,
            "an uncommitted stage must be invisible outside the write transaction"
        );
        Ok(())
    })
    .await;
    outcome.expect("the write commits");

    assert_eq!(
        deactivated_rows(&pool, user).await,
        1,
        "the staged row appears with the commit"
    );
}

#[tokio::test]
async fn dlp3_a_rollback_after_the_hook_ran_leaves_no_event() {
    let pool = pool().await;
    let service = user_service(&pool).await;
    let user = active_user(&service).await;

    // The same hand-written verb, whose LATER step fails after the generic
    // update (hook included) already ran: the whole transaction rolls back.
    let outcome: Result<(), sqlx::Error> = backbone_orm::in_write_tx(&pool, async {
        deactivate(&service, &user)
            .await
            .expect("deactivate inside the write");
        Err(sqlx::Error::InvalidArgument(
            "a later step of the write failed".into(),
        ))
    })
    .await;
    assert!(outcome.is_err(), "the write failed after the hook ran");

    assert_eq!(
        status_of(&pool, user).await.as_deref(),
        Some("active"),
        "the user write rolled back"
    );
    assert_eq!(
        deactivated_rows(&pool, user).await,
        0,
        "the outbox row rolled back with the write it describes"
    );
}

#[tokio::test]
async fn dlp4_the_hook_emits_without_a_write_transaction() {
    let pool = pool().await;
    let service = user_service(&pool).await;
    let user = active_user(&service).await;

    // A hand-written service outside the generic path: it updated the row on
    // its own and runs the hook with no write transaction on the task, so the
    // hook must fall back to staging in a transaction of its own. The entity
    // is rebuilt by serde round-trip because the status field is crate-private.
    let hook = UserDeactivationLifecycle::new(pool.clone(), None);
    let saved = service
        .get_by_id(&user.to_string())
        .await
        .expect("read user")
        .expect("user row");
    let mut value = serde_json::to_value(&saved).expect("serialize user");
    value["status"] = serde_json::json!("inactive");
    let mut entity: backbone_sapiens::domain::entity::User =
        serde_json::from_value(value).expect("rebuild user with inactive status");

    hook.before_update(&mut entity)
        .await
        .expect("before_update");
    assert!(
        !backbone_orm::in_write_tx_scope(),
        "the probe itself must run outside any write transaction"
    );
    hook.after_update(&entity).await.expect("after_update");

    assert_eq!(
        deactivated_rows(&pool, user).await,
        1,
        "the fallback still stages and commits the outbox row"
    );
}
