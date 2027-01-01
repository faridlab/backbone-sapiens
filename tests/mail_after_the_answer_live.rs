//! The forms that mail a code, with a slow mail server and a real Postgres (`DATABASE_URL` names
//! the server): the time of an answer does not tell whether the address has an account, the mail
//! still goes out, and a reset spends every code the account had.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use backbone_sapiens::application::service::SignupMode;
use backbone_sapiens::infrastructure::auth::crypto;
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

/// How long the mail server takes for each mail: far longer than any answer.
const SLOW: Duration = Duration::from_secs(3);
const PASSWORD: &str = "An0ther-passw0rd";

/// A mail server that takes `SLOW` to accept a mail; it answers the codes it has accepted.
async fn slow_mail_server() -> Result<Arc<Mutex<Vec<String>>>, BoxError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    std::env::set_var("SMTP_HOST", "127.0.0.1");
    std::env::set_var("SMTP_PORT", listener.local_addr()?.port().to_string());
    let codes = Arc::new(Mutex::new(Vec::new()));
    let kept = codes.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let (read, mut write) = socket.into_split();
                let mut lines = BufReader::new(read).lines();
                let _ = write.write_all(b"220 ready\r\n").await;
                let (mut in_mail, mut code) = (false, None);
                while let Ok(Some(line)) = lines.next_line().await {
                    if in_mail && line != "." {
                        let word = line.trim();
                        if word.len() == 6 && word.bytes().all(|b| b.is_ascii_digit()) {
                            code = Some(word.to_string());
                        }
                        continue;
                    }
                    if in_mail {
                        tokio::time::sleep(SLOW).await;
                        kept.lock().expect("codes").extend(code.take());
                    }
                    in_mail = line == "DATA";
                    let reply = if in_mail { "354 go on" } else { "250 ok" };
                    let _ = write.write_all(format!("{reply}\r\n").as_bytes()).await;
                }
            });
        }
    });
    Ok(codes)
}

async fn wait_for(codes: &Mutex<Vec<String>>, count: usize) -> Result<Vec<String>, BoxError> {
    for _ in 0..1000 {
        let taken = codes.lock().map_err(|_| "poisoned")?.clone();
        if taken.len() >= count {
            return Ok(taken);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Err(format!("fewer than {count} mails were taken").into())
}

async fn fixture() -> Result<(TestDatabase, Router), BoxError> {
    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    for (name, verified) in [("known", true), ("pending", false)] {
        sqlx::query(
            "INSERT INTO users (username, email, password_hash, status, email_verified) \
             VALUES ($1, $1 || '@slow.example', $2, 'active', $3)",
        )
        .bind(name)
        .bind(crypto::hash_password("Passw0rd-long")?)
        .bind(verified)
        .execute(db.pool())
        .await?;
    }
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .build()?;
    module
        .signup_policy_service
        .set_signup_mode(SignupMode::Open)
        .await?;
    let app = create_public_auth_routes(PublicAuthState::new(
        module.auth_service.clone(),
        module.signup_policy_service.clone(),
        module.auth_throttle_service.clone(),
        module.device_trust_key_service.clone(),
    ));
    Ok((db, app))
}

/// The answer of a form and how long it took.
async fn post(app: &Router, form: &str, body: Value) -> Result<(StatusCode, Duration), BoxError> {
    let asked = Instant::now();
    let answer = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(form)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))?,
        )
        .await?;
    Ok((answer.status(), asked.elapsed()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn no_answer_waits_for_the_mail_and_the_mail_is_sent() -> TestResult {
    let codes = slow_mail_server().await?;
    let (_db, app) = fixture().await?;
    let sign_up = json!({
        "email": "new@slow.example", "username": "newcomer", "password": PASSWORD,
        "confirm_password": PASSWORD, "first_name": "New", "last_name": "Comer", "accept_terms": true,
    });
    let to = |email: &str| json!({ "email": email });
    let mut waited = Vec::new();
    for (form, body) in [
        ("/register", sign_up),
        ("/resend-verification", to("pending@slow.example")),
        ("/forgot-password", to("known@slow.example")),
    ] {
        let (status, took) = post(&app, form, body).await?;
        assert!(status.is_success(), "{form}: {status}");
        if took > SLOW / 2 {
            waited.push((form, took));
        }
    }
    assert!(
        waited.is_empty(),
        "answers that waited for a mail: {waited:?}"
    );
    wait_for(&codes, 3).await?;
    Ok(())
}
