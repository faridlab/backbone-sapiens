//! What the sign-in flows write to the log, on a real Postgres (`DATABASE_URL` names the server)
//! and a fake mail server: no address, name, code, token, password or client address.
//!
//! Everything runs in one test, because the log is captured for the whole process.

use std::io::Write;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use backbone_sapiens::application::service::{ClientInfo, SignupMode};
use backbone_sapiens::domain::entity::UserStatus;
use backbone_sapiens::domain::mfa::totp::{step_at, TotpSeed};
use backbone_sapiens::presentation::dto::{CreateUserDto, UpdateUserDto};
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::TestDb;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

const PASSWORD: &str = "Passw0rd-long";
const NEW_PASSWORD: &str = "ResetPassw0rd-9";
/// Every request comes from another address of this network.
const CLIENTS: &str = "198.51.100.";
const EMAIL: &str = "siti.rahma@reader.example";
/// The mail server refuses this address and repeats it in its answer.
const REFUSED_EMAIL: &str = "budi.refused@reader.example";

/// Libraries below this module whose own lines are not judged here. `backbone-email` up to 3.24.0
/// logs the mail and builds lettre with its logging on; drop both when this crate requires a
/// release without that.
const NOT_JUDGED: &[&str] = &[" lettre::", " backbone_email::"];

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("capture").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A mail server that keeps the text of every mail it takes.
async fn mail_server() -> Result<Arc<Mutex<Vec<String>>>, BoxError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    std::env::set_var("SMTP_HOST", "127.0.0.1");
    std::env::set_var("SMTP_PORT", listener.local_addr()?.port().to_string());
    let mails = Arc::new(Mutex::new(Vec::new()));
    let taken = mails.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let taken = taken.clone();
            tokio::spawn(async move { converse(socket, &taken).await });
        }
    });
    Ok(mails)
}

async fn converse(
    socket: tokio::net::TcpStream,
    mails: &Mutex<Vec<String>>,
) -> std::io::Result<()> {
    let (read, mut write) = socket.into_split();
    let mut lines = BufReader::new(read).lines();
    write.write_all(b"220 fake ESMTP\r\n").await?;
    let mut mail: Option<String> = None;
    while let Some(line) = lines.next_line().await? {
        let reply = match &mut mail {
            Some(text) if line == "." => {
                mails.lock().expect("mails").push(std::mem::take(text));
                mail = None;
                "250 queued".to_string()
            }
            Some(text) => {
                text.push_str(&line);
                text.push('\n');
                continue;
            }
            None if line.starts_with("DATA") => {
                mail = Some(String::new());
                "354 go ahead".to_string()
            }
            None if line.contains(REFUSED_EMAIL) => {
                format!("550 5.1.1 <{REFUSED_EMAIL}> no such mailbox")
            }
            None if line.starts_with("EHLO") => "250-fake\r\n250 8BITMIME".to_string(),
            None => "250 ok".to_string(),
        };
        write.write_all(format!("{reply}\r\n").as_bytes()).await?;
    }
    Ok(())
}

/// The six-digit code in the next mail that has one; mails go out in the background.
async fn next_code(mails: &Mutex<Vec<String>>) -> Result<String, BoxError> {
    for _ in 0..500 {
        let taken = std::mem::take(&mut *mails.lock().map_err(|_| "poisoned")?);
        let code = taken.iter().find_map(|mail| {
            mail.split(|c: char| !c.is_ascii_alphanumeric())
                .find(|word| word.len() == 6 && word.bytes().all(|b| b.is_ascii_digit()))
        });
        if let Some(code) = code {
            // Many people read only the text part, so the code must be in it too.
            let in_text = taken.iter().any(|mail| {
                mail.split("Content-Type: ")
                    .any(|part| part.starts_with("text/plain") && part.contains(code))
            });
            assert!(in_text, "the text part has no code: {taken:?}");
            return Ok(code.to_string());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("no mail with a code was taken".into())
}

fn next_client() -> String {
    static NEXT: AtomicU8 = AtomicU8::new(1);
    format!("{CLIENTS}{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

async fn post(app: &Router, path: &str, body: Value) -> Result<(StatusCode, Value), BoxError> {
    let request = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", next_client())
        .body(Body::from(body.to_string()))?;
    let response = app.clone().oneshot(request).await?;
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await?;
    Ok((
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    ))
}

fn sign_up_body(email: &str, username: &str) -> Value {
    json!({
        "email": email,
        "password": PASSWORD,
        "confirm_password": PASSWORD,
        "accept_terms": true,
        "first_name": "Sitirahma",
        "last_name": "Kusumawardhani",
        "username": username,
    })
}

/// Every text value named like a token anywhere in an answer.
fn tokens_of(answer: &Value, found: &mut Vec<String>) {
    match answer {
        Value::Object(map) => map.iter().for_each(|(key, value)| match value.as_str() {
            Some(text) if key.contains("token") && text.len() > 12 => found.push(text.to_string()),
            _ => tokens_of(value, found),
        }),
        Value::Array(items) => items.iter().for_each(|item| tokens_of(item, found)),
        _ => {}
    }
}

fn code_for(secret: &str, offset: i64) -> Result<String, BoxError> {
    let now = u64::try_from(chrono::Utc::now().timestamp())?;
    let step = step_at(now).checked_add_signed(offset).ok_or("a step")?;
    Ok(TotpSeed::from_base32(secret)?
        .code_at_step(step)
        .as_digits())
}

/// The flows under test, and every private value that went through them.
struct Walk {
    pool: PgPool,
    module: SapiensModule,
    app: Router,
    mails: Arc<Mutex<Vec<String>>>,
    private: Vec<String>,
}

impl Walk {
    /// Post a form and expect `status`; the tokens of the answer join the private values.
    async fn post(&mut self, path: &str, body: Value, expected: StatusCode) -> TestResult {
        let (status, answer) = post(&self.app, path, body).await?;
        assert_eq!(status, expected, "{path}: {answer}");
        tokens_of(&answer, &mut self.private);
        Ok(())
    }

    /// Sign-up, also with an address the mail server refuses.
    async fn sign_up(&mut self) -> TestResult {
        let body = sign_up_body(EMAIL, "sitirahmauser");
        self.post("/register", body, StatusCode::ACCEPTED).await?;
        let code = next_code(&self.mails).await?;
        let body = sign_up_body(REFUSED_EMAIL, "budirefused");
        self.post("/register", body, StatusCode::ACCEPTED).await?;
        let verify = |code: &str| json!({ "email": EMAIL, "code": code });
        self.post("/verify-email", verify("000001"), StatusCode::BAD_REQUEST)
            .await?;
        self.post("/verify-email", verify(&code), StatusCode::OK)
            .await?;
        self.private.push(code);
        Ok(())
    }

    /// Password reset, with a refused code first.
    async fn reset_password(&mut self) -> TestResult {
        let body = json!({ "email": EMAIL });
        self.post("/forgot-password", body, StatusCode::OK).await?;
        let code = next_code(&self.mails).await?;
        let reset = |code: &str| {
            json!({
                "email": EMAIL,
                "token": code,
                "new_password": NEW_PASSWORD,
                "confirm_password": NEW_PASSWORD,
            })
        };
        self.post("/reset-password", reset("000002"), StatusCode::BAD_REQUEST)
            .await?;
        self.post("/reset-password", reset(&code), StatusCode::OK)
            .await?;
        self.private.push(code);
        Ok(())
    }

    /// Sign-in with a code of the authenticator, then with a backup code.
    async fn sign_in_with_codes(&mut self) -> TestResult {
        let user: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(EMAIL)
            .fetch_one(&self.pool)
            .await?;
        let client = ClientInfo {
            ip: next_client(),
            user_agent: None,
        };
        let mfa = self.module.mfa_service.clone();
        let start = mfa.start_enrolment(user, None, &client).await?;
        let first = code_for(&start.secret, -1)?;
        let backup = mfa.confirm_enrolment(user, &first, &client).await?;
        let backup = backup.first().ok_or("a backup code")?.as_str().to_string();
        let second = code_for(&start.secret, 0)?;
        for mut proof in [json!({ "code": second }), json!({ "backup_code": backup })] {
            self.post("/login", sign_in_body(NEW_PASSWORD), StatusCode::OK)
                .await?;
            proof["mfa_token"] = json!(self.private.last().ok_or("a challenge")?);
            self.post("/login/mfa", proof, StatusCode::OK).await?;
        }
        self.private.extend([start.secret, first, second, backup]);
        Ok(())
    }

    /// An address change, and the other writes an administrator makes on an account.
    async fn change_address(&self) -> TestResult {
        let users = &self.module.user_service;
        let account = users
            .create(CreateUserDto {
                username: "sitirahmauser2".into(),
                email: "siti.rahma2@reader.example".into(),
                password_hash: "argon2id-stand-in".repeat(6),
                email_verified: true,
                failed_login_attempts: 0,
                locked_until: None,
                last_login: None,
            })
            .await?;
        // Only the address change of an active account runs its trigger.
        sqlx::query("UPDATE users SET status = 'active' WHERE id = $1")
            .bind(account.id)
            .execute(&self.pool)
            .await?;
        let id = account.id.to_string();
        let changed = UpdateUserDto {
            username: "sitirahmauser2".into(),
            email: "siti.moved@reader.example".into(),
            password_hash: "argon2id-stand-in".repeat(6),
            status: UserStatus::Active,
            email_verified: true,
            failed_login_attempts: 0,
            locked_until: None,
            last_login: None,
        };
        users.update(&id, changed).await?;
        users.soft_delete(&id).await?;
        Ok(())
    }
}

fn sign_in_body(password: &str) -> Value {
    json!({ "email": EMAIL, "password": password })
}

// More than one thread: `backbone-email` up to 3.24.0 blocks its own while the mail server answers.
#[tokio::test(flavor = "multi_thread")]
async fn the_sign_in_flows_log_no_personal_data_and_no_secret() -> TestResult {
    let captured = Captured::default();
    let writer = captured.clone();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    std::env::set_var("CREDENTIAL_MASTER_KEY", "0123456789abcdef0123456789abcdef");
    let mails = mail_server().await?;

    let db = DB.fresh().await?;
    backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
    let module = SapiensModule::builder()
        .with_database(db.pool().clone())
        .with_mfa_issuer("Acme")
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
    let private = [
        "siti.rahma",
        "budi.refused",
        "siti.moved",
        "Sitirahma",
        "Kusumawardhani",
        "sitirahmauser",
        PASSWORD,
        NEW_PASSWORD,
        CLIENTS,
    ];
    let mut walk = Walk {
        pool: db.pool().clone(),
        module,
        app,
        mails,
        private: private.map(str::to_string).into(),
    };

    walk.sign_up().await?;
    let wrong = sign_in_body("Not-the-passw0rd");
    walk.post("/login", wrong, StatusCode::UNAUTHORIZED).await?;
    walk.post("/login", sign_in_body(PASSWORD), StatusCode::OK)
        .await?;
    walk.reset_password().await?;
    walk.sign_in_with_codes().await?;
    walk.change_address().await?;

    let log = String::from_utf8(captured.0.lock().map_err(|_| "poisoned")?.clone())?;
    let judged: Vec<&str> = log
        .lines()
        .filter(|line| !NOT_JUDGED.iter().any(|library| line.contains(library)))
        .collect();
    for expected in [
        "logged in",
        "Failed to send email: permanent error (550)",
        "user.email_changed",
        "user.deleted",
    ] {
        assert!(
            judged.iter().any(|line| line.contains(expected)),
            "{expected:?} was not captured"
        );
    }
    let leaks: Vec<String> = judged
        .iter()
        .flat_map(|line| {
            walk.private
                .iter()
                .filter(|secret| line.contains(secret.as_str()))
                .map(move |secret| format!("{secret:?} in {line}"))
        })
        .collect();
    assert!(leaks.is_empty(), "{}", leaks.join("\n"));
    Ok(())
}
