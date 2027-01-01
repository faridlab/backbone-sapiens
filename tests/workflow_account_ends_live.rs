//! The engine's account deletion and suspension, on a real Postgres (`DATABASE_URL` names the
//! server): a deletion that was asked for takes place, one that was cancelled does not, an
//! administrator is not suspended, and a suspension ends when it was said to.

mod workflow_support;

use serde_json::{json, Value};
use uuid::Uuid;
use workflow_support::{BoxError, Runs, TestResult};

const DELETE: &str = "AccountDeletionRequestedEvent";

fn deletion(user: Uuid, by: Uuid, skip_grace_period: bool) -> Value {
    json!({ "user_id": user, "requested_by": by, "reason": "asked", "skip_grace_period": skip_grace_period })
}

/// Username, address, password hash, status and metadata of a user.
type Account = (String, String, String, String, Value);

async fn account(runs: &Runs, user: Uuid) -> Result<Account, BoxError> {
    Ok(sqlx::query_as(
        "SELECT username, email, password_hash, status::text, metadata FROM users WHERE id = $1",
    )
    .bind(user)
    .fetch_one(runs.pool())
    .await?)
}

async fn assert_deleted(runs: &Runs, user: Uuid, status: &str) -> TestResult {
    let (username, email, hash, stands, metadata) = account(runs, user).await?;
    assert_eq!(username, format!("deleted_{user}"));
    assert_eq!(email, format!("deleted_{user}@deleted.local"));
    assert_eq!((hash.as_str(), stands.as_str()), ("", status));
    assert!(metadata["deleted_at"].is_string(), "{metadata}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deletion_without_a_grace_period_deletes_the_account_and_no_other() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let stays = runs.user("stays").await?;
    let before = account(&runs, stays).await?;
    for (name, status, ends) in [
        ("leaves", "active", "inactive"),
        ("barred", "suspended", "suspended"),
    ] {
        let user = runs.user(name).await?;
        sqlx::query("UPDATE users SET status = $2::user_status WHERE id = $1")
            .bind(user)
            .bind(status)
            .execute(runs.pool())
            .await?;
        let run = runs.deliver(DELETE, deletion(user, admin, true)).await?;
        let (ended, at) = runs.state(run).await?;
        assert_eq!(ended, "completed", "{at}");
        assert_deleted(&runs, user, ends).await?;
    }
    assert_eq!(account(&runs, stays).await?, before);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deletion_waits_for_its_grace_period_and_can_be_cancelled_in_it() -> TestResult {
    let runs = Runs::new().await?;
    let mut asked = Vec::new();
    for name in ["cancels", "leaves"] {
        let user = runs.user(name).await?;
        let run = runs.deliver(DELETE, deletion(user, user, false)).await?;
        runs.deliver("PasswordConfirmedEvent", json!({ "user_id": user }))
            .await?;
        let (status, at) = runs.state(run).await?;
        assert_eq!(status, "waiting", "{at}");
        let (username, .., stands, metadata) = account(&runs, user).await?;
        assert_eq!((username.as_str(), stands.as_str()), (name, "active"));
        assert!(metadata["deletion_scheduled_at"].is_string(), "{metadata}");
        asked.push((user, run));
    }
    let (cancels, cancelled) = asked[0];
    let (leaves, left) = asked[1];

    runs.deliver(
        "AccountDeletionCancelledEvent",
        json!({ "user_id": cancels }),
    )
    .await?;
    runs.time_out().await?;

    let (status, at) = runs.state(cancelled).await?;
    assert_eq!(status, "cancelled", "{at}");
    let (username, .., stands, metadata) = account(&runs, cancels).await?;
    assert_eq!((username.as_str(), stands.as_str()), ("cancels", "active"));
    assert_eq!(metadata.get("deletion_scheduled_at"), None, "{metadata}");

    let (status, at) = runs.state(left).await?;
    assert_eq!(status, "completed", "{at}");
    assert_deleted(&runs, leaves, "inactive").await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_is_not_suspended_and_another_user_is() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let user = runs.user("plain").await?;
    for (target, by, ended, stands) in [
        (admin, user, "failed", "active"),
        (user, admin, "waiting", "suspended"),
    ] {
        let run = runs
            .deliver(
                "UserSuspensionRequestedEvent",
                json!({ "user_id": target, "suspended_by": by, "reason": "rules", "duration": null, "allow_appeal": true }),
            )
            .await?;
        let (status, at) = runs.state(run).await?;
        assert_eq!(status, ended, "{at}");
        assert_eq!(account(&runs, target).await?.3, stands);
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_suspension_ends_after_its_time_or_when_it_is_lifted() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    for (name, duration) in [("timed", Some("1d")), ("lifted", None)] {
        let user = runs.user(name).await?;
        let run = runs
            .deliver(
                "UserSuspensionRequestedEvent",
                json!({ "user_id": user, "suspended_by": admin, "reason": "rules", "duration": duration, "allow_appeal": true }),
            )
            .await?;
        assert_eq!(account(&runs, user).await?.3, "suspended");
        if duration.is_some() {
            runs.time_out().await?;
        } else {
            runs.deliver("UserUnsuspendedEvent", json!({ "user_id": user }))
                .await?;
        }
        let (status, at) = runs.state(run).await?;
        assert_eq!(status, "completed", "{at}");
        assert_eq!(account(&runs, user).await?.3, "active");
    }
    Ok(())
}
