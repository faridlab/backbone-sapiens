//! The limits of the two public forms that send mail, on a real Postgres: signing up, or trying
//! codes, leaves a person their password reset, and neither the two together nor all the forms of
//! one address are let through more often for it.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use backbone_sapiens::presentation::http::{create_public_auth_routes, PublicAuthState};
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::json;
use std::sync::atomic::{AtomicU32, Ordering};
use tower::ServiceExt;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type TestResult = Result<(), BoxError>;

const EMAIL: &str = "reader@limits.example";
const OTHER_CLIENT: Option<&str> = None;

struct Forms {
    _db: TestDatabase,
    app: Router,
}

impl Forms {
    async fn new() -> Result<Self, BoxError> {
        let db = DB.fresh().await?;
        let m = SapiensModule::builder()
            .with_database(db.pool().clone())
            .build()?;
        let app = create_public_auth_routes(PublicAuthState::new(
            m.auth_service.clone(),
            m.signup_policy_service.clone(),
            m.auth_throttle_service.clone(),
            m.device_trust_key_service.clone(),
        ));
        Ok(Self { _db: db, app })
    }

    /// Send a form `times` times, each time from another client unless one is given; answers how
    /// many were let through.
    async fn passed(
        &self,
        form: &str,
        email: &str,
        client: Option<&str>,
        times: usize,
    ) -> Result<usize, BoxError> {
        static CLIENT: AtomicU32 = AtomicU32::new(0);
        let mut passed = 0;
        for _ in 0..times {
            let next = CLIENT.fetch_add(1, Ordering::Relaxed);
            let client = client.map_or_else(
                || format!("10.70.{}.{}", next / 250, next % 250),
                str::to_string,
            );
            let body = json!({
                "email": email,
                "password": "Passw0rd-long",
                "confirm_password": "Passw0rd-long",
                "accept_terms": true,
                "first_name": "A",
                "last_name": "Reader",
                "username": "areader",
                "code": "000000",
            });
            let answer = self
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(form)
                        .header("content-type", "application/json")
                        .header("x-forwarded-for", client)
                        .body(Body::from(body.to_string()))?,
                )
                .await?;
            passed += usize::from(answer.status() != StatusCode::TOO_MANY_REQUESTS);
        }
        Ok(passed)
    }
}

#[tokio::test]
async fn signing_up_three_times_leaves_a_password_reset() -> TestResult {
    let forms = Forms::new().await?;
    let signed_up = forms.passed("/register", EMAIL, OTHER_CLIENT, 3).await?;
    assert_eq!(signed_up, 3);
    let reset = forms
        .passed("/forgot-password", EMAIL, OTHER_CLIENT, 1)
        .await?;
    assert_eq!(reset, 1);
    Ok(())
}

#[tokio::test]
async fn trying_codes_leaves_a_password_reset() -> TestResult {
    let forms = Forms::new().await?;
    let tried = forms
        .passed("/verify-email", EMAIL, OTHER_CLIENT, 6)
        .await?;
    assert_eq!(tried, 6);
    let reset = forms
        .passed("/forgot-password", EMAIL, OTHER_CLIENT, 1)
        .await?;
    assert_eq!(reset, 1);
    Ok(())
}

#[tokio::test]
async fn one_address_passes_no_more_often_than_before() -> TestResult {
    // Three resets at most, and five of the two mail forms together.
    let forms = Forms::new().await?;
    let resets = forms
        .passed("/forgot-password", EMAIL, OTHER_CLIENT, 6)
        .await?;
    assert_eq!(resets, 3);
    let sign_ups = forms.passed("/register", EMAIL, OTHER_CLIENT, 6).await?;
    assert_eq!(resets + sign_ups, 5);

    // Ten of all the forms together.
    let forms = Forms::new().await?;
    let mut passed = forms
        .passed("/verify-email", EMAIL, OTHER_CLIENT, 7)
        .await?;
    passed += forms
        .passed("/forgot-password", EMAIL, OTHER_CLIENT, 3)
        .await?;
    passed += forms.passed("/register", EMAIL, OTHER_CLIENT, 3).await?;
    assert_eq!(passed, 10);
    Ok(())
}

#[tokio::test]
async fn one_client_passes_no_more_often_than_before() -> TestResult {
    let forms = Forms::new().await?;
    let mut passed = 0;
    for n in 0..15 {
        let email = format!("reader{n}@limits.example");
        for form in ["/register", "/forgot-password"] {
            passed += forms.passed(form, &email, Some("10.71.0.1"), 1).await?;
        }
    }
    assert_eq!(passed, 20);
    Ok(())
}
