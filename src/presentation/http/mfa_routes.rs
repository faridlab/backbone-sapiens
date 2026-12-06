//! The signed-in person's two-factor settings: enrol an authenticator app,
//! check a code, use or renew backup codes, turn two-factor off.
//!
//! Exported, not part of `SapiensModule::routes()`: the host mounts it behind
//! whatever authenticates the request, and the user is ALWAYS the one in the
//! verified `AuthContext` — never an id from the request — so a caller can
//! only ever act on their own account. Without an `AuthContext` every route
//! answers 401.
//!
//! The sign-in steps a held sign-in completes (`/login/mfa`, ...) live on the
//! gated public auth router, since their caller has no tokens yet.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use backbone_auth::middleware::AuthContext;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::application::service::mfa_service::{MfaError, MfaProof, MfaService};
use crate::domain::mfa::BackupCode;
use crate::presentation::http::public_auth_routes::client_info;

/// What the two-factor routes act through.
#[derive(Clone)]
pub struct MfaRoutesState {
    mfa: Arc<MfaService>,
}

impl MfaRoutesState {
    /// The routes over `mfa` (share the module's `mfa_service`, so the issuer
    /// it names matches the sign-in's).
    #[must_use]
    pub fn new(mfa: Arc<MfaService>) -> Self {
        Self { mfa }
    }
}

/// The self-service two-factor router. Mount it behind authentication.
pub fn create_mfa_routes(state: MfaRoutesState) -> Router {
    Router::new()
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route("/mfa", get(status))
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route("/mfa/enrolment", post(start_enrolment))
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route("/mfa/enrolment/confirm", post(confirm_enrolment))
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route("/mfa/verify", post(verify))
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route("/mfa/backup-codes/consume", post(consume_backup_code))
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route(
            "/mfa/backup-codes/regenerate",
            post(regenerate_backup_codes),
        )
        // unguarded: self-service; acts only on the caller in the verified AuthContext
        .route("/mfa/disable", post(disable))
        .with_state(state)
}

#[derive(Deserialize)]
struct StartEnrolmentRequest {
    #[serde(default)]
    device_name: Option<String>,
}

#[derive(Deserialize)]
struct CodeRequest {
    code: String,
}

#[derive(Deserialize)]
struct BackupCodeRequest {
    backup_code: String,
}

/// A code or a backup code, exactly one.
#[derive(Deserialize)]
pub(crate) struct ProofRequest {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    backup_code: Option<String>,
}

impl ProofRequest {
    /// The proof, or `None` when neither or both were sent.
    pub(crate) fn into_proof(self) -> Option<MfaProof> {
        match (self.code, self.backup_code) {
            (Some(code), None) => Some(MfaProof::Code(code)),
            (None, Some(code)) => Some(MfaProof::BackupCode(code)),
            _ => None,
        }
    }
}

/// The caller, from the verified context the host's authentication set.
fn caller(auth: Option<Extension<AuthContext>>) -> Option<Uuid> {
    auth.and_then(|Extension(ctx)| Uuid::parse_str(&ctx.user_id).ok())
}

/// The refusal of a request no authentication vouched for.
fn unauthenticated() -> Response {
    error_body(
        StatusCode::UNAUTHORIZED,
        "authentication required",
        "UNAUTHENTICATED",
    )
}

fn error_body(status: StatusCode, message: &str, code: &str) -> Response {
    (status, Json(json!({ "error": message, "code": code }))).into_response()
}

/// The answer to a two-factor refusal: its message and stable code, with the
/// status that says what the client can do about it. Storage failures answer a
/// bare 500 with no detail.
pub(crate) fn mfa_error_response(error: &MfaError) -> Response {
    let status = match error {
        MfaError::CodeMalformed => StatusCode::BAD_REQUEST,
        MfaError::CodeInvalid | MfaError::CodeReplayed | MfaError::BackupCodeInvalid => {
            StatusCode::UNPROCESSABLE_ENTITY
        }
        MfaError::DeviceLocked => StatusCode::TOO_MANY_REQUESTS,
        MfaError::NotEnrolled
        | MfaError::AlreadyEnrolled
        | MfaError::NoPendingEnrolment
        | MfaError::TooManyDevices
        | MfaError::DuplicateDeviceName => StatusCode::CONFLICT,
        MfaError::ChallengeInvalid => StatusCode::UNAUTHORIZED,
        MfaError::UserNotFound => StatusCode::NOT_FOUND,
        MfaError::SecretStoreUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        MfaError::Database(e) => {
            tracing::error!(error = %e, "two-factor storage failed");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        MfaError::Internal(e) => {
            tracing::error!(error = %e, "two-factor failed");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    error_body(status, &error.to_string(), error.code())
}

/// The backup codes as the client shows them, once.
pub(crate) fn backup_codes_json(codes: &[BackupCode]) -> serde_json::Value {
    json!(codes.iter().map(BackupCode::as_str).collect::<Vec<_>>())
}

/// GET /mfa — whether two-factor is on, an enrolment waits, and how many
/// backup codes remain.
async fn status(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    match state.mfa.status(user).await {
        Ok(s) => Json(json!({
            "enrolled": s.enrolled,
            "enrolment_pending": s.enrolment_pending,
            "backup_codes_remaining": s.backup_codes_remaining,
        }))
        .into_response(),
        Err(e) => mfa_error_response(&e),
    }
}

/// POST /mfa/enrolment — start (or restart) enrolment: the secret and the
/// `otpauth://` URL, shown once.
async fn start_enrolment(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
    headers: HeaderMap,
    body: Option<Json<StartEnrolmentRequest>>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    let name = body.and_then(|Json(b)| b.device_name);
    match state
        .mfa
        .start_enrolment(user, name.as_deref(), &client_info(&headers))
        .await
    {
        Ok(start) => Json(json!({
            "device_id": start.device_id,
            "secret": start.secret,
            "otpauth_url": start.otpauth_url,
        }))
        .into_response(),
        Err(e) => mfa_error_response(&e),
    }
}

/// POST /mfa/enrolment/confirm — confirm with the first code; answers the ten
/// backup codes, this once.
async fn confirm_enrolment(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
    headers: HeaderMap,
    Json(req): Json<CodeRequest>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    match state
        .mfa
        .confirm_enrolment(user, &req.code, &client_info(&headers))
        .await
    {
        Ok(codes) => Json(json!({ "enrolled": true, "backup_codes": backup_codes_json(&codes) }))
            .into_response(),
        Err(e) => mfa_error_response(&e),
    }
}

/// POST /mfa/verify — check a current code (a step-up before a sensitive act).
async fn verify(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
    Json(req): Json<CodeRequest>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    match state.mfa.verify_code(user, &req.code).await {
        Ok(()) => Json(json!({ "verified": true })).into_response(),
        Err(e) => mfa_error_response(&e),
    }
}

/// POST /mfa/backup-codes/consume — use one backup code; answers how many remain.
async fn consume_backup_code(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
    headers: HeaderMap,
    Json(req): Json<BackupCodeRequest>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    match state
        .mfa
        .consume_backup_code(user, &req.backup_code, &client_info(&headers))
        .await
    {
        Ok(remaining) => {
            Json(json!({ "verified": true, "backup_codes_remaining": remaining })).into_response()
        }
        Err(e) => mfa_error_response(&e),
    }
}

/// POST /mfa/backup-codes/regenerate — a new batch for a current code; the old
/// codes stop working.
async fn regenerate_backup_codes(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
    headers: HeaderMap,
    Json(req): Json<CodeRequest>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    match state
        .mfa
        .regenerate_backup_codes(user, &req.code, &client_info(&headers))
        .await
    {
        Ok(codes) => Json(json!({ "backup_codes": backup_codes_json(&codes) })).into_response(),
        Err(e) => mfa_error_response(&e),
    }
}

/// POST /mfa/disable — turn two-factor off, on a current code or a backup code.
async fn disable(
    State(state): State<MfaRoutesState>,
    auth: Option<Extension<AuthContext>>,
    headers: HeaderMap,
    Json(req): Json<ProofRequest>,
) -> Response {
    let Some(user) = caller(auth) else {
        return unauthenticated();
    };
    let Some(proof) = req.into_proof() else {
        return error_body(
            StatusCode::BAD_REQUEST,
            "send a code or a backup code",
            "MFA_PROOF_REQUIRED",
        );
    };
    match state
        .mfa
        .disable(user, &proof, &client_info(&headers))
        .await
    {
        Ok(()) => Json(json!({ "enrolled": false })).into_response(),
        Err(e) => mfa_error_response(&e),
    }
}
