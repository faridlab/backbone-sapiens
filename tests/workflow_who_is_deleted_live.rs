//! Who can have an account deleted, when, and what stays of it, on a real Postgres (`DATABASE_URL`
//! names the server). The event names the requester, so the run itself has to ask whether that
//! person may do this.

mod workflow_support;

use backbone_sapiens::infrastructure::auth::crypto;
use serde_json::{json, Value};
use uuid::Uuid;
use workflow_support::{BoxError, Runs, TestResult};

const DELETE: &str = "AccountDeletionRequestedEvent";

fn deletion(user: Uuid, by: Value, skip_grace_period: Value) -> Value {
    let mut event = json!({ "user_id": user, "reason": "asked" });
    event["requested_by"] = by;
    event["skip_grace_period"] = skip_grace_period;
    event
}

async fn is_deleted(runs: &Runs, user: Uuid) -> Result<bool, BoxError> {
    Ok(
        sqlx::query_scalar("SELECT metadata->>'deleted_at' IS NOT NULL FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(runs.pool())
            .await?,
    )
}

/// How many grants of a role `user` still has.
async fn grants(runs: &Runs, user: Uuid) -> Result<i64, BoxError> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM user_roles WHERE user_id = $1 AND metadata->>'deleted_at' IS NULL",
    )
    .bind(user)
    .fetch_one(runs.pool())
    .await?)
}

/// Ask for a deletion that must be refused.
async fn assert_refused(runs: &Runs, event: Value, user: Uuid) -> TestResult {
    let run = runs.deliver(DELETE, event.clone()).await?;
    let (status, at) = runs.state(run).await?;
    assert_eq!(status, "failed", "{event}: {at}");
    assert!(!is_deleted(runs, user).await?, "{event}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_administrator_deletes_the_account_of_another_person() -> TestResult {
    let runs = Runs::new().await?;
    runs.admin("boss").await?;
    let plain = runs.user("plain").await?;
    let former = runs.admin("former").await?;
    sqlx::query("UPDATE user_roles SET metadata = jsonb_build_object('deleted_at', now()) WHERE user_id = $1")
        .bind(former)
        .execute(runs.pool())
        .await?;
    let user = runs.user("stays").await?;
    for by in [
        json!(plain),
        json!(former),
        json!(Uuid::new_v4()),
        json!("nobody"),
        Value::Null,
    ] {
        for skip in [json!(true), json!(false)] {
            assert_refused(&runs, deletion(user, by.clone(), skip), user).await?;
        }
    }
    assert_refused(
        &runs,
        json!({ "user_id": user, "skip_grace_period": true }),
        user,
    )
    .await?;

    let many = runs.user("many").await?;
    runs.grant_many(many).await?;
    runs.grant(many, "ADMIN").await?;
    let owner = runs.user("owner").await?;
    runs.grant(owner, "SUPER_ADMIN").await?;
    for (name, by) in [("first", many), ("second", owner)] {
        let user = runs.user(name).await?;
        let run = runs
            .deliver(DELETE, deletion(user, json!(by), json!(true)))
            .await?;
        let (status, at) = runs.state(run).await?;
        assert_eq!(status, "completed", "{at}");
        assert!(is_deleted(&runs, user).await?);
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_grace_period_is_skipped_only_when_the_request_says_so() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    for (n, (own, skip, waits)) in [
        (false, Value::Null, true),
        (false, json!("yes"), true),
        (false, json!(false), true),
        (false, json!(true), false),
        (true, Value::Null, true),
        (true, json!("yes"), true),
        (true, json!(true), false),
    ]
    .into_iter()
    .enumerate()
    {
        let user = runs.user(&format!("asked{n}")).await?;
        let by = if own { user } else { admin };
        let mut event = deletion(user, json!(by), skip.clone());
        if skip.is_null() {
            event
                .as_object_mut()
                .ok_or("no event")?
                .remove("skip_grace_period");
        }
        let run = runs.deliver(DELETE, event).await?;
        if own {
            assert!(runs
                .state(run)
                .await?
                .1
                .starts_with("require_password_confirmation"));
            runs.deliver("PasswordConfirmedEvent", json!({ "user_id": user }))
                .await?;
        }
        let (status, at) = runs.state(run).await?;
        assert_eq!(
            status,
            if waits { "waiting" } else { "completed" },
            "own: {own}, skip: {skip}, {at}"
        );
        assert_eq!(
            is_deleted(&runs, user).await?,
            !waits,
            "own: {own}, skip: {skip}"
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_id_in_capitals_is_the_same_person() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let user = runs.user("own").await?;
    let capitals = user.to_string().to_uppercase();
    let run = runs
        .deliver(DELETE, deletion(user, json!(capitals), json!(true)))
        .await?;
    let (status, at) = runs.state(run).await?;
    assert_eq!(status, "waiting", "the password is not asked for: {at}");
    assert!(at.starts_with("require_password_confirmation"), "{at}");

    let user = runs.user("cancels").await?;
    let mut event = deletion(user, json!(admin), json!(false));
    event["user_id"] = json!(user.to_string().to_uppercase());
    let run = runs.deliver(DELETE, event).await?;
    runs.deliver("AccountDeletionCancelledEvent", json!({ "user_id": user }))
        .await?;
    let (status, at) = runs.state(run).await?;
    assert_eq!(status, "cancelled", "{at}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_administrator_stays() -> TestResult {
    let runs = Runs::new().await?;
    let first = runs.admin("first").await?;
    assert_refused(&runs, deletion(first, json!(first), json!(true)), first).await?;

    // One who cannot sign in is no administrator to leave the accounts to.
    let second = runs.user("second").await?;
    runs.grant(second, "SUPER_ADMIN").await?;
    sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1")
        .bind(second)
        .execute(runs.pool())
        .await?;
    assert_refused(&runs, deletion(first, json!(first), json!(true)), first).await?;
    sqlx::query("UPDATE users SET status = 'active' WHERE id = $1")
        .bind(second)
        .execute(runs.pool())
        .await?;

    // Both may go when they ask; when the time comes the second one is the last.
    let mut asked = Vec::new();
    for (user, by) in [(first, second), (second, first)] {
        let run = runs
            .deliver(DELETE, deletion(user, json!(by), json!(false)))
            .await?;
        assert_eq!(runs.state(run).await?.0, "waiting");
        asked.push((user, run));
    }
    runs.time_out().await?;
    let mut left = Vec::new();
    for (user, run) in asked {
        let (status, at) = runs.state(run).await?;
        if is_deleted(&runs, user).await? {
            assert_eq!(status, "completed", "{at}");
        } else {
            assert_eq!(status, "failed", "{at}");
            assert_eq!(
                grants(&runs, user).await?,
                1,
                "the role is taken from the one who stays"
            );
            left.push(user);
        }
    }
    assert_eq!(left.len(), 1, "one administrator is left");
    let scheduled: bool =
        sqlx::query_scalar("SELECT metadata ? 'deletion_scheduled_at' FROM users WHERE id = $1")
            .bind(left[0])
            .fetch_one(runs.pool())
            .await?;
    assert!(!scheduled, "the one who stays is not noted as leaving");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_account_leaves_no_code_no_key_no_role_and_no_address_in_its_run() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let stays = runs.user("stays").await?;
    let leaves = runs.user("leaves").await?;
    runs.grant_many(leaves).await?;
    for (user, mark) in [(stays, "a"), (leaves, "b")] {
        sqlx::query(
            "INSERT INTO sapiens.email_verification_tokens \
             (user_id, token, email, token_type, expires_at, status, metadata) \
             SELECT $1, $2, email, 'account_creation', now() + interval '30 min', 'pending', '{}' \
             FROM users WHERE id = $1",
        )
        .bind(user)
        .bind(mark.repeat(64))
        .execute(runs.pool())
        .await?;
        sqlx::query(
            "INSERT INTO sapiens.device_trust_keys (user_id, scope, key_hash, expires_at) \
             VALUES ($1, 'x', $2, now() + interval '30 day')",
        )
        .bind(user)
        .bind(mark.repeat(64))
        .execute(runs.pool())
        .await?;
    }
    let run = runs
        .deliver(DELETE, deletion(leaves, json!(admin), json!(true)))
        .await?;
    let (status, at) = runs.state(run).await?;
    assert_eq!(status, "completed", "{at}");
    for (user, left) in [(stays, 1i64), (leaves, 0)] {
        for table in ["email_verification_tokens", "device_trust_keys"] {
            let rows: i64 = sqlx::query_scalar(&format!(
                "SELECT count(*) FROM sapiens.{table} WHERE user_id = $1"
            ))
            .bind(user)
            .fetch_one(runs.pool())
            .await?;
            assert_eq!(rows, left, "{table}");
        }
    }
    assert_eq!(grants(&runs, leaves).await?, 0);

    // The other ways a run ends: cancelled, refused, and never confirmed.
    let cancels = runs.user("cancels").await?;
    runs.deliver(DELETE, deletion(cancels, json!(admin), json!(false)))
        .await?;
    runs.deliver(
        "AccountDeletionCancelledEvent",
        json!({ "user_id": cancels }),
    )
    .await?;
    let silent = runs.user("silent").await?;
    runs.deliver(DELETE, deletion(silent, json!(silent), json!(false)))
        .await?;
    runs.time_out().await?;
    assert_refused(&runs, deletion(silent, json!(stays), json!(true)), silent).await?;
    let held: Vec<String> = sqlx::query_scalar(
        "SELECT i.status::text || ' ' || i.context::text FROM sapiens.bb_workflow_instances i \
         WHERE i.context::text ~ '(leaves|cancels|silent)'",
    )
    .fetch_all(runs.pool())
    .await?;
    assert_eq!(held, Vec::<String>::new());
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_verification_code_changes_nothing_on_a_deleted_account() -> TestResult {
    let runs = Runs::new().await?;
    let user = runs.user("gone").await?;
    sqlx::query(
        "INSERT INTO sapiens.email_verification_tokens \
         (user_id, token, email, token_type, expires_at, status, metadata) \
         VALUES ($1, $2, 'gone@runs.example', 'account_creation', now() + interval '30 min', 'pending', '{}')",
    )
    .bind(user)
    .bind(crypto::hash_token("123456"))
    .execute(runs.pool())
    .await?;
    sqlx::query(
        "UPDATE users SET email_verified = FALSE, \
         metadata = metadata || jsonb_build_object('deleted_at', now()) WHERE id = $1",
    )
    .bind(user)
    .execute(runs.pool())
    .await?;
    let verified = runs
        .module
        .auth_service
        .verify_email("gone@runs.example", "123456")
        .await;
    assert!(verified.is_err());
    let verified: bool = sqlx::query_scalar("SELECT email_verified FROM users WHERE id = $1")
        .bind(user)
        .fetch_one(runs.pool())
        .await?;
    assert!(!verified);
    Ok(())
}
