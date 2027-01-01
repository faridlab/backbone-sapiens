//! What the workflow engine stores of a run, on a real Postgres (`DATABASE_URL` names the server):
//! at no step of any workflow, and in no event one stages, is there a password hash. Operators,
//! relays and backups read those rows, and a run that failed stays for good.

mod workflow_support;

use std::collections::BTreeSet;

use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;
use workflow_support::{Runs, TestResult, HASH};

/// Every workflow the engine runs; each is taken to every kind of ending it has.
const WORKFLOWS: [&str; 8] = [
    "AccountDeletion",
    "DataExportRequest",
    "ImpersonationRequest",
    "PasswordReset",
    "SecurityEventResponse",
    "TemporaryPermissionGrant",
    "UserAnonymizationRequest",
    "UserSuspension",
];

async fn run_the_deletions(runs: &Runs, admin: Uuid) -> TestResult {
    let asked = |user: Uuid, by: Uuid, now: bool| json!({ "user_id": user, "requested_by": by, "reason": "asked", "skip_grace_period": now });
    let event = "AccountDeletionRequestedEvent";

    let cancels = runs.user("cancels").await?;
    runs.deliver(event, asked(cancels, cancels, false)).await?;
    let confirmed = json!({ "user_id": cancels });
    runs.deliver("PasswordConfirmedEvent", confirmed.clone())
        .await?;
    runs.deliver("AccountDeletionCancelledEvent", confirmed)
        .await?;

    let leaves = runs.user("leaves").await?;
    runs.deliver(event, asked(leaves, leaves, false)).await?;
    runs.deliver("PasswordConfirmedEvent", json!({ "user_id": leaves }))
        .await?;
    // The password never comes.
    let forgets = runs.user("forgets").await?;
    runs.deliver(event, asked(forgets, forgets, false)).await?;
    runs.time_out().await?;

    let removed = runs.user("removed").await?;
    runs.deliver(event, asked(removed, admin, true)).await?;
    runs.deliver(event, asked(Uuid::new_v4(), admin, true))
        .await?;
    // A cascade that cannot finish: the run fails late and its row stays.
    let stuck = runs.user("stuck").await?;
    sqlx::query(
        "ALTER TABLE users ADD CONSTRAINT stuck CHECK (username NOT LIKE 'deleted_%') NOT VALID",
    )
    .execute(runs.pool())
    .await?;
    runs.deliver(event, asked(stuck, admin, true)).await?;
    sqlx::query("ALTER TABLE users DROP CONSTRAINT stuck")
        .execute(runs.pool())
        .await?;
    Ok(())
}

async fn run_the_suspensions(runs: &Runs, admin: Uuid) -> TestResult {
    let asked = |user: Uuid, by: Uuid, duration: Option<&str>| json!({ "user_id": user, "suspended_by": by, "reason": "rules", "duration": duration, "allow_appeal": true });
    let event = "UserSuspensionRequestedEvent";
    let lifted = runs.user("lifted").await?;
    runs.deliver(event, asked(lifted, admin, None)).await?;
    runs.deliver("UserUnsuspendedEvent", json!({ "user_id": lifted }))
        .await?;
    let timed = runs.user("timed").await?;
    runs.deliver(event, asked(timed, admin, Some("1d"))).await?;
    let kept = runs.user("kept").await?;
    runs.deliver(event, asked(kept, admin, None)).await?;
    runs.time_out().await?;
    let own = runs.user("own").await?;
    runs.deliver(event, asked(own, own, None)).await?;
    Ok(())
}

async fn run_the_resets(runs: &Runs) -> TestResult {
    let event = "PasswordResetRequestedEvent";
    let asked = |name: &str| json!({ "email": format!("{name}@runs.example"), "ip_address": "203.0.113.7" });
    let resets = runs.user("resets").await?;
    runs.deliver(event, asked("resets")).await?;
    runs.deliver("PasswordResetCompletedEvent", json!({ "user_id": resets }))
        .await?;
    runs.user("ignores").await?;
    runs.deliver(event, asked("ignores")).await?;
    runs.time_out().await?;
    runs.deliver(event, asked("unknown")).await?;
    let inactive = runs.user("inactive").await?;
    sqlx::query("UPDATE users SET status = 'inactive' WHERE id = $1")
        .bind(inactive)
        .execute(runs.pool())
        .await?;
    runs.deliver(event, asked("inactive")).await?;
    Ok(())
}

async fn run_the_admin_requests(runs: &Runs, admin: Uuid) -> TestResult {
    let plain = runs.user("plain").await?;
    for by in [admin, plain] {
        let user = runs
            .user(&format!("anon{}", &by.simple().to_string()[..8]))
            .await?;
        runs.deliver(
            "AnonymizationRequestedEvent",
            json!({ "user_id": user, "method": "full", "requested_by": by, "reason": "asked", "retention_days": 30 }),
        )
        .await?;
    }
    for target in [plain, admin] {
        runs.deliver(
            "ImpersonationRequestedEvent",
            json!({ "admin_id": admin, "target_user_id": target, "reason": "a question that support was asked", "max_duration_minutes": 10 }),
        )
        .await?;
    }
    runs.time_out().await?;
    for severity in ["critical", "low"] {
        let event: Uuid = sqlx::query_scalar(
            "INSERT INTO sapiens.security_events (user_id, event_type, severity, description, ip_address) \
             VALUES ($1, 'suspicious_login', $2::security_event_severity, 'seen', '203.0.113.7') RETURNING id",
        )
        .bind(plain)
        .bind(severity)
        .fetch_one(runs.pool())
        .await?;
        runs.deliver(
            "SecurityEventCreatedEvent",
            json!({ "event_id": event, "event_type": "suspicious_login", "severity": severity, "user_id": plain, "ip_address": "203.0.113.7" }),
        )
        .await?;
    }
    // Nobody looks at them, not even after the reminder.
    runs.time_out().await?;
    runs.time_out().await
}

async fn run_the_exports_and_grants(runs: &Runs, admin: Uuid) -> TestResult {
    let reader = runs.user("reader").await?;
    let later = Utc::now() + Duration::days(2);
    // The second has no right to the first one's data.
    let other = runs.user("other").await?;
    for by in [reader, other] {
        sqlx::query(
            "INSERT INTO sapiens.data_exports (user_id, requested_by, format, requested_at, expires_at, status, justification) \
             VALUES ($1, $2, 'json', now(), $3, 'pending', 'a question of the reader')",
        )
        .bind(reader)
        .bind(by)
        .bind(later)
        .execute(runs.pool())
        .await?;
        runs.deliver(
            "DataExportRequestedEvent",
            json!({ "user_id": reader, "requested_by": by, "format": "json", "includes": [] }),
        )
        .await?;
    }
    let permission: Uuid = sqlx::query_scalar(
        "INSERT INTO permissions (name, resource, action) VALUES ('reports:read', 'reports', 'read') RETURNING id",
    )
    .fetch_one(runs.pool())
    .await?;
    sqlx::query(
        "INSERT INTO sapiens.temporary_permissions (user_id, permission_id, granted_by, expires_at, reason, status) \
         VALUES ($1, $2, $3, $4, 'a busy week', 'pending')",
    )
    .bind(reader)
    .bind(permission)
    .bind(admin)
    .bind(later)
    .execute(runs.pool())
    .await?;
    for expires in [later, Utc::now() - Duration::days(1)] {
        runs.deliver(
            "TemporaryPermissionGrantedEvent",
            json!({ "user_id": reader, "permission_id": permission, "granted_by": admin, "expires_at": expires.to_rfc3339() }),
        )
        .await?;
    }
    runs.deliver(
        "TemporaryPermissionExpiredEvent",
        json!({ "user_id": reader, "permission_id": permission }),
    )
    .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn no_run_holds_a_password_hash_at_any_step() -> TestResult {
    let runs = Runs::new().await?;
    let admin = runs.admin("boss").await?;
    run_the_deletions(&runs, admin).await?;
    run_the_suspensions(&runs, admin).await?;
    run_the_resets(&runs).await?;
    run_the_admin_requests(&runs, admin).await?;
    run_the_exports_and_grants(&runs, admin).await?;

    let seen: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT workflow, status, coalesce(step, ''), held FROM public.run_history ORDER BY seq",
    )
    .fetch_all(runs.pool())
    .await?;
    let holding: BTreeSet<String> = seen
        .iter()
        .filter(|(.., held)| held.contains("$argon2"))
        .map(|(workflow, status, step, _)| format!("{workflow} {status} at {step}"))
        .collect();
    assert!(
        holding.is_empty(),
        "runs with a password hash: {holding:#?}"
    );

    // The runs went far enough for that to mean something.
    let endings: BTreeSet<String> = seen
        .iter()
        .map(|(workflow, status, ..)| format!("{workflow} {status}"))
        .collect();
    let reached = |workflow: &str, statuses: &[&str]| {
        statuses
            .iter()
            .any(|status| endings.contains(&format!("{workflow} {status}")))
    };
    for workflow in WORKFLOWS {
        // A reset never fails, and these two cannot complete yet: one of their steps writes what
        // the module refuses. Take a workflow off the list when it can.
        let fails = workflow != "PasswordReset";
        let completes = !["UserAnonymizationRequest", "ImpersonationRequest"].contains(&workflow);
        assert!(
            (!completes || reached(workflow, &["completed"]))
                && (!fails || reached(workflow, &["failed", "compensated"])),
            "{workflow} did not end in every way: {endings:#?}"
        );
    }

    let staged: Vec<String> = sqlx::query_scalar(
        "SELECT event_type FROM sapiens.outbox_events WHERE payload::text LIKE '%$argon2%' \
         UNION ALL SELECT event_type FROM public.outbox_events WHERE payload::text LIKE '%$argon2%'",
    )
    .fetch_all(runs.pool())
    .await?;
    assert_eq!(staged, Vec::<String>::new());
    Ok(())
}

/// A run that was waiting when the whole row stopped being kept has the user only as `user`.
#[tokio::test(flavor = "multi_thread")]
async fn a_reset_that_waited_through_the_update_still_names_the_person() -> TestResult {
    let runs = Runs::new().await?;
    let user = runs.user("waited").await?;
    let run = runs
        .deliver(
            "PasswordResetRequestedEvent",
            json!({ "email": "waited@runs.example", "ip_address": "203.0.113.7" }),
        )
        .await?;
    sqlx::query(
        "UPDATE sapiens.bb_workflow_instances \
         SET context = (context - 'user_id' - 'username' - 'user_status') || jsonb_build_object('user', $2::jsonb) \
         WHERE trigger_event_id = $1",
    )
    .bind(run)
    .bind(json!({ "id": user, "username": "waited", "status": "active", "password_hash": HASH }))
    .execute(runs.pool())
    .await?;
    runs.deliver("PasswordResetCompletedEvent", json!({ "user_id": user }))
        .await?;

    let (status, at) = runs.state(run).await?;
    assert_eq!(status, "completed", "{at}");
    let mail: String = sqlx::query_scalar(
        "SELECT payload::text FROM sapiens.outbox_events WHERE payload::text LIKE '%password_changed%'",
    )
    .fetch_one(runs.pool())
    .await?;
    assert!(mail.contains(r#""username": "waited""#), "{mail}");
    Ok(())
}
