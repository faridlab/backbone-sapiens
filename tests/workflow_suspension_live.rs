//! Whose suspension a run of the suspension workflow lifts, and who cannot be suspended, on a real
//! Postgres (`DATABASE_URL` names the server). Several suspensions can follow each other on one
//! account, each with a run that waits; a run may end its own and no other.

mod workflow_support;

use std::collections::HashMap;

use serde_json::{json, Value};
use uuid::Uuid;
use workflow_support::{BoxError, Runs, TestResult};

async fn suspend(
    runs: &Runs,
    user: Uuid,
    by: Uuid,
    duration: Option<&str>,
) -> Result<Uuid, BoxError> {
    runs.deliver(
        "UserSuspensionRequestedEvent",
        json!({ "user_id": user, "suspended_by": by, "reason": "rules", "duration": duration, "allow_appeal": true }),
    )
    .await
}

async fn lifted(runs: &Runs, user: Uuid) -> TestResult {
    runs.deliver("UserUnsuspendedEvent", json!({ "user_id": user }))
        .await?;
    Ok(())
}

async fn status(runs: &Runs, user: Uuid) -> Result<String, BoxError> {
    Ok(
        sqlx::query_scalar("SELECT status::text FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(runs.pool())
            .await?,
    )
}

/// Move the user with a verb of the machine, as the code of a host does, outside the workflow.
async fn by_hand(runs: &Runs, user: Uuid, verb: &str, to: &str) -> TestResult {
    let fields = HashMap::from([("status".to_string(), json!(to))]);
    let users = &runs.module.user_service;
    backbone_core::write_guard::as_transition(
        verb,
        Box::pin(users.partial_update(&user.to_string(), fields)),
    )
    .await?;
    assert_eq!(status(runs, user).await?, to);
    Ok(())
}

/// Make the suspension of `user` look as the version before this one left it: without a note of
/// the run that made it.
async fn from_the_older_version(runs: &Runs, user: Uuid) -> TestResult {
    sqlx::query("UPDATE users SET metadata = metadata - 'suspended_by_run' WHERE id = $1")
        .bind(user)
        .execute(runs.pool())
        .await?;
    Ok(())
}

async fn assert_state(runs: &Runs, run: Uuid, expected: &str) -> TestResult {
    let (stands, at) = runs.state(run).await?;
    assert_eq!(stands, expected, "{at}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_timer_does_not_end_the_suspension_that_replaced_its_own() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let user = runs.user("longer").await?;
    let short = suspend(&runs, user, admin, Some("1d")).await?;
    let permanent = suspend(&runs, user, admin, None).await?;
    sqlx::query("UPDATE sapiens.bb_workflow_instances SET wait_due_at = now() - interval '1 minute' WHERE trigger_event_id = $1")
        .bind(short)
        .execute(runs.pool())
        .await?;
    runs.module.background_tasks().timer_sweep().await?;
    assert_state(&runs, short, "completed").await?;
    assert_state(&runs, permanent, "waiting").await?;
    assert_eq!(status(&runs, user).await?, "suspended");
    lifted(&runs, user).await?;
    assert_state(&runs, permanent, "completed").await?;
    assert_eq!(status(&runs, user).await?, "active");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_suspension_lifted_by_hand_ends_its_run_and_not_the_next_suspension() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;

    // The host says that it lifted the suspension.
    let told = runs.user("told").await?;
    let short = suspend(&runs, told, admin, Some("1d")).await?;
    by_hand(&runs, told, "unsuspend", "active").await?;
    lifted(&runs, told).await?;
    assert_state(&runs, short, "completed").await?;
    let permanent = suspend(&runs, told, admin, None).await?;

    // The host says nothing, and suspends again in the workflow or without it.
    let silent = runs.user("silent").await?;
    suspend(&runs, silent, admin, Some("1d")).await?;
    by_hand(&runs, silent, "unsuspend", "active").await?;
    suspend(&runs, silent, admin, None).await?;
    let outside = runs.user("outside").await?;
    suspend(&runs, outside, admin, Some("1d")).await?;
    by_hand(&runs, outside, "unsuspend", "active").await?;
    by_hand(&runs, outside, "suspend", "suspended").await?;

    runs.time_out().await?;
    assert_state(&runs, permanent, "expired").await?;
    for user in [told, silent, outside] {
        assert_eq!(status(&runs, user).await?, "suspended");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_of_the_profile_does_not_keep_a_suspension_from_ending() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let user = runs.user("renamed").await?;
    suspend(&runs, user, admin, Some("1d")).await?;
    let fields = HashMap::from([("username".to_string(), json!("another"))]);
    runs.module
        .user_service
        .partial_update(&user.to_string(), fields)
        .await?;
    runs.time_out().await?;
    assert_eq!(status(&runs, user).await?, "active");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_suspension_from_the_older_version_ends_and_leaves_a_newer_one() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;

    let own = runs.user("own").await?;
    suspend(&runs, own, admin, Some("1d")).await?;
    from_the_older_version(&runs, own).await?;

    // Both older: only the order of the runs tells them apart.
    let twice = runs.user("twice").await?;
    suspend(&runs, twice, admin, Some("1d")).await?;
    suspend(&runs, twice, admin, None).await?;
    from_the_older_version(&runs, twice).await?;

    // The newer one was made by this version, in the workflow and by hand.
    let newer = runs.user("newer").await?;
    suspend(&runs, newer, admin, Some("1d")).await?;
    from_the_older_version(&runs, newer).await?;
    suspend(&runs, newer, admin, None).await?;
    let outside = runs.user("outside").await?;
    suspend(&runs, outside, admin, Some("1d")).await?;
    from_the_older_version(&runs, outside).await?;
    by_hand(&runs, outside, "unsuspend", "active").await?;
    by_hand(&runs, outside, "suspend", "suspended").await?;

    runs.time_out().await?;
    assert_eq!(status(&runs, own).await?, "active");
    for user in [twice, newer, outside] {
        assert_eq!(status(&runs, user).await?, "suspended");
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_a_suspension_does_not_bring_a_deleted_account_back() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let user = runs.user("gone").await?;
    let run = suspend(&runs, user, admin, Some("1d")).await?;
    runs.deliver(
        "AccountDeletionRequestedEvent",
        json!({ "user_id": user, "requested_by": admin, "reason": "asked", "skip_grace_period": true }),
    )
    .await?;
    runs.time_out().await?;
    assert_state(&runs, run, "completed").await?;
    let (stands, metadata): (String, Value) =
        sqlx::query_as("SELECT status::text, metadata FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(runs.pool())
            .await?;
    assert_eq!(stands, "suspended");
    assert!(metadata["deleted_at"].is_string(), "{metadata}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn no_administrator_is_suspended_however_many_roles_they_hold() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    let owner = runs.user("owner").await?;
    runs.grant(owner, "SUPER_ADMIN").await?;
    let many = runs.user("many").await?;
    runs.grant_many(many).await?;
    runs.grant(many, "ADMIN").await?;
    let plain = runs.user("plain").await?;
    for user in [owner, many] {
        let run = suspend(&runs, user, admin, None).await?;
        assert_state(&runs, run, "failed").await?;
        assert_eq!(status(&runs, user).await?, "active");
    }
    // Roles that cannot be read refuse too.
    sqlx::raw_sql("ALTER TABLE user_roles RENAME TO user_roles_away")
        .execute(runs.pool())
        .await?;
    let run = suspend(&runs, plain, admin, None).await?;
    assert_ne!(runs.state(run).await?.0, "waiting");
    assert_eq!(status(&runs, plain).await?, "active");
    Ok(())
}
