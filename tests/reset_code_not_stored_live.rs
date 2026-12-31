//! The engine's `PasswordReset` run, on a real Postgres: the code goes into the mail and nowhere
//! else. The instance row and the staged events are read by operators, relays and backups, so a
//! code, a link or a password hash in them is a way into the account.
//!
//! The module builds its mail adapter from `SMTP_HOST` / `SMTP_PORT`, so the test points them at a
//! local server that keeps what it is sent. `DATABASE_URL` names the database server.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use backbone_outbox::OutboxRecord;
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::TestDb;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

const EMAIL: &str = "reader@reset.example";

/// A mail server that takes every mail and keeps all it is told.
async fn mail_server() -> Result<Arc<Mutex<String>>, BoxError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    std::env::set_var("SMTP_HOST", "127.0.0.1");
    std::env::set_var("SMTP_PORT", listener.local_addr()?.port().to_string());
    let heard = Arc::new(Mutex::new(String::new()));
    let kept = heard.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let (read, mut write) = socket.into_split();
                let mut lines = BufReader::new(read).lines();
                let mut reply = "220 ready";
                let mut in_mail = false;
                loop {
                    if !in_mail || reply.starts_with("354") {
                        let _ = write.write_all(format!("{reply}\r\n").as_bytes()).await;
                    }
                    let Ok(Some(line)) = lines.next_line().await else {
                        return;
                    };
                    in_mail = (in_mail || line == "DATA") && line != ".";
                    reply = if line == "DATA" {
                        "354 go on"
                    } else {
                        "250 ok"
                    };
                    kept.lock().expect("mails").extend([line.as_str(), "\n"]);
                }
            });
        }
    });
    Ok(heard)
}

/// The six-digit words of a text.
fn codes_in(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.len() == 6 && word.bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reset_run_mails_a_code_that_works_and_stores_none() -> TestResult {
    let heard = mail_server().await?;
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let unit = Uuid::new_v4();
    sqlx::query("INSERT INTO organization.org_units (id, kind) VALUES ($1, 'company')")
        .bind(unit)
        .execute(db.pool())
        .await?;
    let password_hash = crypto::hash_password("Passw0rd-long")?;
    sqlx::query(
        "INSERT INTO users (username, email, password_hash, status, email_verified) \
         VALUES ('resetreader', $1, $2, 'active', TRUE)",
    )
    .bind(EMAIL)
    .bind(&password_hash)
    .execute(db.pool())
    .await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;

    module
        .background_tasks()
        .deliver(OutboxRecord {
            id: Uuid::new_v4(),
            event_type: "PasswordResetRequestedEvent".into(),
            aggregate_type: "PasswordResetToken".into(),
            aggregate_id: Uuid::new_v4().to_string(),
            company_id: Uuid::nil(),
            org_unit_id: Some(unit),
            payload: json!({ "email": EMAIL, "ip_address": "203.0.113.7" }),
            occurred_at: chrono::Utc::now(),
            correlation_id: None,
            causation_id: None,
            version: 1,
        })
        .await?;

    let run: String = sqlx::query_scalar(
        "SELECT concat(i.status, ' ', i.current_step, ' ', i.last_error, ' ', i.context) \
         FROM sapiens.bb_workflow_instances i WHERE i.workflow = 'PasswordReset'",
    )
    .fetch_one(db.pool())
    .await?;
    assert!(
        run.starts_with("waiting wait_for_password_change"),
        "the run got past the code: {run}"
    );
    let staged: Vec<String> =
        sqlx::query_scalar("SELECT concat(event_type, ' ', payload) FROM sapiens.outbox_events")
            .fetch_all(db.pool())
            .await?;
    let stored = format!("{run}\n{}", staged.join("\n"));
    assert_eq!(codes_in(&stored), Vec::<String>::new(), "stored: {stored}");
    for secret in ["/reset-password", "$argon2"] {
        assert!(!stored.contains(secret), "{secret} in: {stored}");
    }

    // The mail has the code, and the code sets a new password.
    let mut mailed = Vec::new();
    for _ in 0..250 {
        mailed = codes_in(&heard.lock().map_err(|_| "poisoned")?);
        if !mailed.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let code = mailed.first().ok_or("no mail with a code was sent")?;
    let app = create_public_auth_routes(PublicAuthState::new(
        module.auth_service.clone(),
        module.signup_policy_service.clone(),
        module.auth_throttle_service.clone(),
        module.device_trust_key_service.clone(),
    ));
    let answer = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/reset-password")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": EMAIL,
                        "token": code,
                        "new_password": "An0ther-passw0rd",
                        "confirm_password": "An0ther-passw0rd",
                    })
                    .to_string(),
                ))?,
        )
        .await?;
    assert_eq!(answer.status(), StatusCode::OK);
    Ok(())
}
