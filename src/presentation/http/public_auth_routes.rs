//! The GATED public auth router — sapiens' only intended public auth surface.
//!
//! ## Mounting contract (binding on every host)
//!
//! This router is **exported, never mounted**. `SapiensModule::routes()` does
//! not include it and must never grow it: whether (and where) the public auth
//! forms answer is a HOST decision, taken deliberately per deployment.
//! Mounting it requires the host to:
//!
//! 1. mount it at a base it chose, verified free of the host's own session
//!    bridge (a host-owned `/api/v1/auth` login/me/refresh bridge already
//!    answers on some deployments — double-registering that base panics the
//!    router at boot);
//! 2. front it with the reverse proxy (Caddy) so client addresses arrive in
//!    `x-forwarded-for` / `x-real-ip` — the per-IP throttle keys on those
//!    headers and degrades to one shared bucket without them;
//! 3. accept the declared posture: signup is a kill-switchable POLICY
//!    (default OFF — a fresh database has no policy row and refuses every
//!    registration), forms are throttled per-identity AND per-IP, and every
//!    reply is shaped so an anonymous requester cannot learn whether an
//!    identity exists.
//!
//! ## What is deliberately absent
//!
//! - No `check-username` / `check-email` style endpoints — direct identity
//!   enumeration oracles; removed with the router they lived in.
//! - No GET path that sends or verifies anything (the historical
//!   `GET /verify-email` is gone: verification codes are submitted, never
//!   carried on a link someone else can fire).
//! - No registration result detail: the register reply is the SAME status,
//!   body and shape whether the address was newly registered or already
//!   existed (`AuthService::register_via_public_form`).

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use chrono::TimeDelta;
use serde::Deserialize;

use crate::application::service::auth_throttle::{ThrottleDecision, ThrottleLimit};
use crate::application::service::signup_policy::{InvitationVerifier, SignupMode};
use crate::application::service::{
    AccessTokenLogout, AuthService, AuthError, AuthThrottleService, ClientInfo, DeviceTrustKeyService,
    LoginOutcome, LoginResult, RegisterInput, SignupPolicyService,
};
use crate::infrastructure::auth::crypto;
use crate::infrastructure::auth::refresh_cookie::{PresentedCookie, RefreshCookies};
use crate::presentation::http::mfa_routes::{mfa_error_response, ProofRequest};

// ── Declared throttle postures (Tier B) ─────────────────────────────────────
//
// Per-identity buckets key on the SUBMITTED address (normalized), per-IP
// buckets on the client address. Both are durable fixed windows — they hold
// across restarts and replicas. Change the posture here, not in handlers.

/// The forms that send mail to an address anyone may type, together:
/// self-service registration and the password-reset request. Generous for a
/// human, useless for enumeration.
const MAIL_FORMS_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(5, TimeDelta::hours(1));
const MAIL_FORMS_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(20, TimeDelta::hours(1));
/// Prefix of the bucket subjects those two share.
const MAIL_FORMS_BUCKET: &str = "mail-forms";
/// The two mail forms also count in the bucket of the bare address or client,
/// which the login and code forms share, up to the largest number any of those
/// is let through with. So a few failed sign-ins or codes no longer use up a
/// person's reset, and all the forms together pass no more often than before.
const ALL_FORMS_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(10, TimeDelta::hours(1));
const ALL_FORMS_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(30, TimeDelta::hours(1));
/// Login: tight enough to blunt credential stuffing.
const LOGIN_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(10, TimeDelta::minutes(15));
const LOGIN_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(30, TimeDelta::minutes(15));
/// Password-reset request (an email-sending form): the tightest of all.
const FORGOT_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(3, TimeDelta::hours(1));
const FORGOT_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(20, TimeDelta::hours(1));
/// Prefix of that form's bucket subjects, so that signing up does not use up
/// its counts.
const FORGOT_BUCKET: &str = "forgot-password";
/// Reset-code submission: a six-digit code lives 15 minutes, so the address
/// and the client get a handful of tries each (the service also burns the
/// pending code after five refusals for an address).
const RESET_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(10, TimeDelta::hours(1));
const RESET_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(30, TimeDelta::hours(1));
/// Prefix of the reset form's bucket subjects, so its counts never share a
/// bucket with the other forms' (which key on the bare address or client).
const RESET_BUCKET: &str = "reset-password";
/// Verification-code submission.
const VERIFY_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(10, TimeDelta::hours(1));
const VERIFY_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(60, TimeDelta::hours(1));
/// Asking for a new verification code: an email-sending form, as tight as the
/// password-reset one.
const RESEND_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(3, TimeDelta::hours(1));
const RESEND_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(20, TimeDelta::hours(1));
/// Prefix of that form's bucket subjects, so that signing up does not use up
/// its counts.
const RESEND_BUCKET: &str = "resend-verification";
/// The second sign-in step. Each challenge allows five codes on its own; these
/// buckets bound how many challenges one address can burn through.
const MFA_CHALLENGE_IDENTITY_LIMIT: ThrottleLimit =
    ThrottleLimit::identity_const(10, TimeDelta::minutes(15));
const MFA_CHALLENGE_IP_LIMIT: ThrottleLimit = ThrottleLimit::ip_const(30, TimeDelta::minutes(15));

/// A refresh the host may still refuse.
#[non_exhaustive]
pub struct RefreshAttempt<'a> {
    /// The very token the refresh is about to spend, from the body or whichever
    /// cookie it was read from.
    pub token: &'a str,
    /// The request's headers.
    pub headers: &'a HeaderMap,
}

/// Why a host refuses a refresh, with the answer the client gets.
pub enum RefreshRefusal {
    /// The sign-in is over for this client: the cookie the token came from is
    /// cleared.
    SignedOut(axum::response::Response),
    /// Not now, for example because the host could not tell: the cookie stays,
    /// so that the client can try again.
    TryAgain(axum::response::Response),
}

/// A host's own limits on a session, asked before every refresh spends its
/// token. A host that puts a layer in front of the router instead has to find
/// the token itself, and misses it when a cookie is named differently.
///
/// The check does not end the refused sign-in; a host that wants it ended does
/// that itself.
#[async_trait::async_trait]
pub trait RefreshCheck: Send + Sync {
    /// Let the refresh go on, or refuse it.
    async fn check(&self, attempt: RefreshAttempt<'_>) -> Result<(), RefreshRefusal>;
}

/// Everything the gated handlers need, wired from the module build. The
/// invitation verifier is optional: with none wired, `InvitationOnly` mode
/// refuses every registration (fail-closed by construction) — the portal
/// module (the invitation issuer) or the host wires the real one.
#[derive(Clone)]
pub struct PublicAuthState {
    auth: Arc<AuthService>,
    signup_policy: Arc<SignupPolicyService>,
    throttle: Arc<AuthThrottleService>,
    #[allow(dead_code)] // reserved for the step-up flow the host mounts later
    device_trust_keys: Arc<DeviceTrustKeyService>,
    invitation_verifier: Option<Arc<dyn InvitationVerifier>>,
    /// The httpOnly refresh-cookie mode: the origins allowed to hold a cookie,
    /// its name for each, and its Path. None (the default) keeps the body-token
    /// contract exactly as before — cookie mode is opt-in per host.
    cookie_mode: Option<RefreshCookies>,
    refresh_check: Option<Arc<dyn RefreshCheck>>,
}

impl PublicAuthState {
    pub fn new(
        auth: Arc<AuthService>,
        signup_policy: Arc<SignupPolicyService>,
        throttle: Arc<AuthThrottleService>,
        device_trust_keys: Arc<DeviceTrustKeyService>,
    ) -> Self {
        Self {
            auth,
            signup_policy,
            throttle,
            device_trust_keys,
            invitation_verifier: None,
            cookie_mode: None,
            refresh_check: None,
        }
    }

    /// Wire the invitation verifier (the portal module's Tier A credential
    /// check). Without this, invitation-only mode refuses everything.
    pub fn with_invitation_verifier(
        mut self,
        verifier: Arc<dyn InvitationVerifier>,
    ) -> Self {
        self.invitation_verifier = Some(verifier);
        self
    }

    /// Opt the mount into the httpOnly refresh cookie: browser clients (an
    /// `Origin` matching one of `origins`) get the refresh token as a
    /// cookie scoped to `path` — the mount base this router answers under —
    /// and never in a response body. The origins list must be exactly the
    /// browser origins the deployment serves; `*` is not an origin.
    pub fn with_cookie_mode(self, origins: Vec<String>, path: String) -> Self {
        self.with_refresh_cookies(RefreshCookies::unchecked(path, origins))
    }

    /// Ask `check` before every refresh ([`RefreshCheck`]).
    #[must_use]
    pub fn with_refresh_check(mut self, check: Arc<dyn RefreshCheck>) -> Self {
        self.refresh_check = Some(check);
        self
    }

    /// Cookie mode for a host with several browser apps, each with a refresh
    /// cookie of its own ([`RefreshCookies::with_app`]): signing in to one then
    /// leaves the others signed in.
    #[must_use]
    pub fn with_refresh_cookies(mut self, cookies: RefreshCookies) -> Self {
        self.cookie_mode = Some(cookies);
        self
    }

    /// The cookies to answer this request with: `Some` for a browser this mount
    /// trusts with one. The `Origin` header is browser-mandatory on cross-origin
    /// POSTs and absent from mobile/CLI clients, and it must name a configured
    /// origin.
    fn browser_cookies(&self, headers: &HeaderMap) -> Option<&RefreshCookies> {
        self.cookie_mode.as_ref().filter(|cookies| cookies.allows(headers))
    }

    /// The refresh cookies of the app the request comes from.
    fn presented_cookies(&self, headers: &HeaderMap) -> Vec<PresentedCookie> {
        match &self.cookie_mode {
            Some(cookies) => cookies.presented(headers),
            None => RefreshCookies::unchecked(String::new(), Vec::new()).presented(headers),
        }
    }
}

/// Build the gated public auth router. NOT part of `SapiensModule::routes()`;
/// see the module docs for the mounting contract.
pub fn create_public_auth_routes(state: PublicAuthState) -> Router {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/verify-email", post(verify_email))
        // unguarded: whoever asks has no account they can sign in to yet; every address gets one answer
        .route("/resend-verification", post(resend_verification))
        .route("/forgot-password", post(forgot_password))
        .route("/reset-password", post(reset_password))
        .route("/change-password", post(change_password))
        // unguarded: the second sign-in step; its caller has no token yet, only the challenge it was given
        .route("/login/mfa", post(login_mfa))
        // unguarded: enrolment a policy requires before sign-in; authorised by the enrolment challenge
        .route("/login/mfa/enrolment", post(login_mfa_enrolment))
        // unguarded: enrolment a policy requires before sign-in; authorised by the enrolment challenge
        .route("/login/mfa/enrolment/confirm", post(login_mfa_enrolment_confirm))
        .with_state(state)
}

// ── helpers ─────────────────────────────────────────────────────────────────

fn json_body(status: StatusCode, key: &str, message: &str) -> axum::response::Response {
    (status, Json(serde_json::json!({ key: message }))).into_response()
}

fn accepted(message: &str) -> axum::response::Response {
    json_body(StatusCode::OK, "message", message)
}

fn bad_request(message: &str) -> axum::response::Response {
    json_body(StatusCode::BAD_REQUEST, "error", message)
}

fn refused(message: &str) -> axum::response::Response {
    json_body(StatusCode::FORBIDDEN, "error", message)
}

fn unauthorized(message: &str) -> axum::response::Response {
    json_body(StatusCode::UNAUTHORIZED, "error", message)
}

fn throttled() -> axum::response::Response {
    json_body(
        StatusCode::TOO_MANY_REQUESTS,
        "error",
        "Too many attempts. Please try again later.",
    )
}

/// Where a request came from, as the two-factor rows record it.
pub(crate) fn client_info(headers: &HeaderMap) -> ClientInfo {
    ClientInfo {
        ip: client_ip(headers),
        user_agent: headers
            .get(axum::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string),
    }
}

/// The client address the per-IP buckets key on. Behind the reverse proxy the
/// proxy-set `x-forwarded-for` (first hop) or `x-real-ip` carries it; without
/// either header every caller shares one bucket — degrading closed, never open.
fn client_ip(headers: &HeaderMap) -> String {
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = xff.split(',').next() {
            let ip = first.trim();
            if !ip.is_empty() {
                return ip.to_string();
            }
        }
    }
    if let Some(real) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        if !real.trim().is_empty() {
            return real.trim().to_string();
        }
    }
    "unknown".to_string()
}

/// Run both throttle dimensions for a form submission. Every refusal is the
/// same 429 body regardless of which dimension tripped. A `bucket` prefixes
/// both subjects, so that form's counts are its own; `None` keys on the bare
/// identity and client address.
async fn throttle_gate(
    svc: &AuthThrottleService,
    headers: &HeaderMap,
    bucket: Option<&str>,
    identity: &str,
    identity_limit: ThrottleLimit,
    ip_limit: ThrottleLimit,
) -> Option<axum::response::Response> {
    let ip = client_ip(headers);
    let (identity, ip) = match bucket {
        Some(bucket) => (format!("{bucket}:{identity}"), format!("{bucket}:{ip}")),
        None => (identity.to_string(), ip),
    };
    if svc.check_and_increment(identity_limit, &identity).await == ThrottleDecision::Refused {
        return Some(throttled());
    }
    if svc.check_and_increment(ip_limit, &ip).await == ThrottleDecision::Refused {
        return Some(throttled());
    }
    None
}

/// The limits a form that mails the submitted address shares with the others.
async fn mail_forms_gate(
    svc: &AuthThrottleService,
    headers: &HeaderMap,
    email: &str,
) -> Option<axum::response::Response> {
    let refused = throttle_gate(
        svc,
        headers,
        Some(MAIL_FORMS_BUCKET),
        email,
        MAIL_FORMS_IDENTITY_LIMIT,
        MAIL_FORMS_IP_LIMIT,
    )
    .await;
    if refused.is_some() {
        return refused;
    }
    throttle_gate(svc, headers, None, email, ALL_FORMS_IDENTITY_LIMIT, ALL_FORMS_IP_LIMIT).await
}

// ── request payloads ────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct RegisterRequest {
    email: String,
    password: String,
    confirm_password: String,
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    last_name: Option<String>,
    #[serde(default)]
    accept_terms: bool,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    invitation_token: Option<String>,
}

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
    /// Keep me signed in (browser mode only): the refresh cookie persists
    /// for the token's lifetime instead of dying with the browser. Ignored
    /// in body mode, which carries no cookie.
    #[serde(default)]
    remember_me: bool,
}

#[derive(Deserialize)]
struct RefreshRequest {
    refresh_token: String,
}

#[derive(Deserialize)]
struct MfaLoginRequest {
    mfa_token: String,
    #[serde(flatten)]
    proof: ProofRequest,
}

#[derive(Deserialize)]
struct MfaEnrolmentRequest {
    mfa_token: String,
}

#[derive(Deserialize)]
struct MfaEnrolmentConfirmRequest {
    mfa_token: String,
    code: String,
}

#[derive(Deserialize)]
struct VerifyEmailRequest {
    email: String,
    code: String,
}

#[derive(Deserialize)]
struct ResendVerificationRequest {
    email: String,
}

#[derive(Deserialize)]
struct ForgotPasswordRequest {
    email: String,
}

#[derive(Deserialize)]
struct ResetPasswordRequest {
    /// The address the code was mailed to. Optional only so its absence is a
    /// named 400 rather than a deserialization error: the code is redeemed
    /// for this account only.
    #[serde(default)]
    email: Option<String>,
    token: String,
    new_password: String,
    confirm_password: String,
}

#[derive(Deserialize)]
struct ChangePasswordRequest {
    /// Optional in cookie mode: a browser presents its httpOnly cookie
    /// instead of a body token (the handler falls back to it).
    #[serde(default)]
    refresh_token: Option<String>,
    current_password: String,
    new_password: String,
    confirm_password: String,
}

// ── handlers ────────────────────────────────────────────────────────────────

/// POST /register — the policy-gated, throttled, de-oracled signup form.
///
/// Order: throttle → policy → (invitation) → de-oracled registration. Every
/// refusal carries a uniform body that reveals nothing about the account
/// table; the success reply is IDENTICAL for a newly-registered and an
/// already-existing address.
async fn register(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> axum::response::Response {
    if let Some(response) = mail_forms_gate(&state.throttle, &headers, &req.email).await {
        return response;
    }

    match state.signup_policy.signup_mode().await {
        SignupMode::Off => {
            return refused("Registration is currently disabled");
        }
        SignupMode::InvitationOnly => {
            let Some(verifier) = state.invitation_verifier.clone() else {
                // No verifier wired: invitation mode cannot verify anything,
                // so it refuses everything. Fail-closed by construction.
                return refused("Registration is currently disabled");
            };
            let Some(token) = req.invitation_token.as_deref() else {
                return bad_request("An invitation is required to register");
            };
            // An unreadable verifier outcome and a revoked credential are the
            // SAME refusal: "invalid or revoked invitation" must not separate
            // them, or the revocation list becomes an oracle.
            let verified = match verifier.verify(token).await {
                Some(inv) => !state.signup_policy.invitation_is_revoked(&inv.credential_id).await,
                None => false,
            };
            if !verified {
                return refused("Invalid or revoked invitation");
            }
        }
        SignupMode::Open => {}
    }

    let input = RegisterInput {
        email: req.email,
        password: req.password,
        confirm_password: req.confirm_password,
        first_name: req.first_name,
        last_name: req.last_name,
        accept_terms: req.accept_terms,
        username: req.username,
    };

    match state.auth.register_via_public_form(input).await {
        Ok(_) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({
                "message": "If the submission is valid, your account has been created and a verification email sent where required."
            })),
        )
            .into_response(),
        Err(AuthError::Validation(msg)) => bad_request(&msg),
        // Only a chosen username is ever refused as taken, never an address.
        Err(AuthError::Conflict(msg)) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": msg, "code": "USERNAME_ALREADY_EXISTS" })),
        )
            .into_response(),
        Err(_) => {
            // Internal failures get the generic 500 — never a detail leak.
            axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// POST /login — throttled both dimensions; unknown identity, wrong password,
/// locked and inactive accounts all answer the SAME 401 body (the service
/// equalizes verification cost so they are timing-indistinguishable too).
/// An unverified address is named, but only after the right password: 403 with
/// the code `EMAIL_NOT_VERIFIED`.
/// In cookie mode (an `Origin` matching the armed allowlist) the refresh
/// token rides `Set-Cookie` and the body omits it entirely.
async fn login(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> axum::response::Response {
    if let Some(response) = throttle_gate(
        &state.throttle,
        &headers,
        None,
        &req.email,
        LOGIN_IDENTITY_LIMIT,
        LOGIN_IP_LIMIT,
    )
    .await
    {
        return response;
    }

    match state
        .auth
        .login(&req.email, &req.password, req.remember_me, &client_info(&headers))
        .await
    {
        Ok(LoginOutcome::Tokens { tokens, mfa_enrolment_due }) => {
            let extra = mfa_enrolment_due
                .map(|due| serde_json::json!({ "mfa_enrolment_due_at": due.to_rfc3339() }));
            token_response(&state, &headers, &tokens, req.remember_me, extra).await
        }
        // The password is right and a second step is needed: the body carries
        // the challenge and no token. 200, since the first step succeeded.
        Ok(LoginOutcome::MfaRequired(challenge)) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "mfa_required": true,
                "mfa_token": challenge.token,
                "expires_in": challenge.expires_in,
                "methods": ["totp", "backup_code"],
            })),
        )
            .into_response(),
        // The policy requires enrolment and the grace has passed: 403, so a
        // client that does not know the step fails instead of signing in.
        Ok(LoginOutcome::MfaEnrolmentRequired(challenge)) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "Two-factor sign-in must be set up before signing in",
                "code": "MFA_ENROLMENT_REQUIRED",
                "enrolment_required": true,
                "mfa_token": challenge.token,
                "expires_in": challenge.expires_in,
            })),
        )
            .into_response(),
        Err(AuthError::InvalidCredentials) => unauthorized("Invalid email or password"),
        // A locked or inactive account answers like a wrong password.
        Err(AuthError::AccountLocked) => unauthorized("Invalid email or password"),
        // This says that the password is right, to whoever sent it. Accepted, so
        // that the owner learns what to do next.
        Err(AuthError::EmailNotVerified) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Email not verified", "code": "EMAIL_NOT_VERIFIED" })),
        )
            .into_response(),
        Err(AuthError::AccountInactive(_)) => unauthorized("Invalid email or password"),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The answer of a completed sign-in: the access token in the body, and the
/// refresh token in the body (mobile, CLI) or, for a browser of an armed
/// cookie mode, in an httpOnly cookie that persists only when remembered.
/// `extra` fields are merged into the body.
///
/// The new cookie takes the place of the one the browser sent, so the sign-in
/// that one belonged to ends, also when its token was spent: whoever refreshed
/// it, this browser has let go of it. Only here, where the sign-in has succeeded
/// and the origin is allowed. The new sign-in has committed, so the locks of two
/// accounts are never held together.
async fn token_response(
    state: &PublicAuthState,
    headers: &HeaderMap,
    tokens: &LoginResult,
    remember_me: bool,
    extra: Option<serde_json::Value>,
) -> axum::response::Response {
    let mut body = serde_json::json!({
        "access_token": tokens.access_token,
        "expires_in": tokens.expires_in,
    });
    if let (Some(serde_json::Value::Object(fields)), Some(target)) = (extra, body.as_object_mut()) {
        target.extend(fields);
    }
    if let Some(cookies) = state.browser_cookies(headers) {
        let response = with_refresh_cookie(cookies, headers, tokens, remember_me, &[], body);
        if let (StatusCode::OK, Some(replaced)) = (response.status(), cookies.own(headers)) {
            // failure-ignored: the person is signed in; the older sign-in then ends by its idle limit.
            if let Err(err) = state.auth.logout_session(&replaced.token).await {
                tracing::error!(error = %err, "a new sign-in could not end the one it replaced");
            }
        }
        return response;
    }
    body["refresh_token"] = serde_json::json!(tokens.refresh_token);
    (StatusCode::OK, Json(body)).into_response()
}

/// `body` with the refresh token of `tokens` in the app's cookie, which clears
/// those of `used` that have another name.
fn with_refresh_cookie(
    cookies: &RefreshCookies,
    headers: &HeaderMap,
    tokens: &LoginResult,
    remember_me: bool,
    used: &[PresentedCookie],
    body: serde_json::Value,
) -> axum::response::Response {
    // 30 days: the session row's own refresh lifetime.
    let max_age = remember_me.then_some(2_592_000_i64);
    match cookies.arm(headers, &tokens.refresh_token, max_age, used) {
        Ok(set) => {
            let mut response = (StatusCode::OK, Json(body)).into_response();
            for cookie in set {
                response.headers_mut().append(axum::http::header::SET_COOKIE, cookie);
            }
            response
        }
        Err(err) => {
            tracing::error!(error = %err, "refresh cookie path cannot be carried in a header; check the auth mount's cookie path");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The answer to a refused held sign-in: a dead challenge, a refused code, or
/// an account that changed since the password step. Account refusals keep the
/// login's single 401 body.
fn held_sign_in_refusal(error: &AuthError) -> axum::response::Response {
    match error {
        AuthError::Mfa(e) => mfa_error_response(e),
        AuthError::InvalidCredentials
        | AuthError::AccountLocked
        | AuthError::EmailNotVerified
        | AuthError::AccountInactive(_) => unauthorized("Invalid email or password"),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Throttle a held sign-in step by its challenge and by address. The bucket
/// keys on the token's hash: the token itself is a credential and is not stored.
async fn challenge_throttle(
    state: &PublicAuthState,
    headers: &HeaderMap,
    mfa_token: &str,
) -> Option<axum::response::Response> {
    throttle_gate(
        &state.throttle,
        headers,
        None,
        &crypto::hash_token(mfa_token),
        MFA_CHALLENGE_IDENTITY_LIMIT,
        MFA_CHALLENGE_IP_LIMIT,
    )
    .await
}

/// POST /login/mfa — the second sign-in step: `{mfa_token, code}` or
/// `{mfa_token, backup_code}`. Answers the tokens exactly as `/login` does.
/// The challenge is single use, lives five minutes and allows five tries.
async fn login_mfa(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<MfaLoginRequest>,
) -> axum::response::Response {
    if let Some(response) = challenge_throttle(&state, &headers, &req.mfa_token).await {
        return response;
    }
    let Some(proof) = req.proof.into_proof() else {
        return bad_request("Send a code or a backup code");
    };
    let client = client_info(&headers);
    match state.auth.complete_mfa_login(&req.mfa_token, &proof, &client).await {
        Ok(tokens) => {
            let remembered = state.auth.is_remembered(&tokens.refresh_token).await;
            token_response(&state, &headers, &tokens, remembered, None).await
        }
        Err(e) => held_sign_in_refusal(&e),
    }
}

/// POST /login/mfa/enrolment — `{mfa_token}` of an enrolment challenge:
/// start enrolment, answering the secret and the `otpauth://` URL.
async fn login_mfa_enrolment(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<MfaEnrolmentRequest>,
) -> axum::response::Response {
    if let Some(response) = challenge_throttle(&state, &headers, &req.mfa_token).await {
        return response;
    }
    match state.auth.start_mfa_enrolment_login(&req.mfa_token, &client_info(&headers)).await {
        Ok(start) => Json(serde_json::json!({
            "device_id": start.device_id,
            "secret": start.secret,
            "otpauth_url": start.otpauth_url,
        }))
        .into_response(),
        Err(e) => held_sign_in_refusal(&e),
    }
}

/// POST /login/mfa/enrolment/confirm — `{mfa_token, code}`: confirm the
/// enrolment and complete the sign-in. Answers the tokens and, this once, the
/// ten backup codes.
async fn login_mfa_enrolment_confirm(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<MfaEnrolmentConfirmRequest>,
) -> axum::response::Response {
    if let Some(response) = challenge_throttle(&state, &headers, &req.mfa_token).await {
        return response;
    }
    let client = client_info(&headers);
    match state.auth.complete_mfa_enrolment_login(&req.mfa_token, &req.code, &client).await {
        Ok(done) => {
            let remembered = state.auth.is_remembered(&done.tokens.refresh_token).await;
            let extra = serde_json::json!({ "backup_codes": done.backup_codes });
            token_response(&state, &headers, &done.tokens, remembered, Some(extra)).await
        }
        Err(e) => held_sign_in_refusal(&e),
    }
}

/// Parse the optional refresh body: empty (or absent) is cookie mode —
/// None; a non-empty body that is not a refresh request is a 400, never
/// silently treated as cookie mode.
fn body_refresh_token(bytes: &axum::body::Bytes) -> Result<Option<String>, axum::response::Response> {
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(None);
    }
    serde_json::from_slice::<RefreshRequest>(bytes)
        .map(|req| Some(req.refresh_token))
        .map_err(|_| bad_request("Invalid request body"))
}

/// POST /refresh — rotate the refresh token. The absolute and idle session
/// postures (`SESSION_TIMEOUT_POLICY`) are enforced in the service: an
/// idle-expired session is revoked, not refreshed, and a replayed (already
/// rotated) token revokes its whole family. The token comes from the body
/// (mobile/CLI contract, unchanged) or, when the body is empty, from the
/// httpOnly cookie — and a cookie-sourced refresh must carry an allowed
/// `Origin` (the CSRF defense for the cookie lane).
async fn refresh(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> axum::response::Response {
    let body_token = match body_refresh_token(&bytes) {
        Ok(token) => token,
        Err(response) => return response,
    };
    let (token, used) = match body_token {
        Some(token) => (token, None),
        None => match state.presented_cookies(&headers).into_iter().next() {
            Some(cookie) => (cookie.token.clone(), Some(cookie)),
            None => return unauthorized("Invalid or expired refresh token"),
        },
    };
    let browser = state.browser_cookies(&headers);
    if used.is_some() && browser.is_none() {
        return json_body(StatusCode::FORBIDDEN, "error", "Origin not allowed");
    }
    if let Some(check) = &state.refresh_check {
        let attempt = RefreshAttempt { token: &token, headers: &headers };
        match check.check(attempt).await {
            Ok(()) => {}
            Err(RefreshRefusal::TryAgain(answer)) => return answer,
            Err(RefreshRefusal::SignedOut(answer)) => {
                return match browser {
                    Some(cookies) if used.is_some() => {
                        clear_cookies(answer, cookies, &headers, used.as_slice())
                    }
                    _ => answer,
                };
            }
        }
    }

    match state.auth.refresh_token(&token).await {
        Ok(result) => {
            let mut body = serde_json::json!({
                "access_token": result.access_token,
                "expires_in": result.expires_in,
            });
            if let Some(cookies) = browser {
                // The family's persistence choice rides the rotation: a
                // remembered session's cookie keeps its Max-Age here too.
                let remembered = state.auth.is_remembered(&token).await;
                return with_refresh_cookie(cookies, &headers, &result, remembered, used.as_slice(), body);
            }
            body["refresh_token"] = serde_json::json!(result.refresh_token);
            (StatusCode::OK, Json(body)).into_response()
        }
        Err(AuthError::Validation(msg)) => bad_request(&msg),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Which sign-ins `POST /logout` ends, from the body's optional `scope`.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LogoutScope {
    /// Only the sign-in the presented refresh token belongs to.
    Session,
    /// Every sign-in of the account; what a request without `scope` asks for.
    All,
}

/// Read `scope` from a logout body. A body without one, including an empty or
/// unreadable body, means [`LogoutScope::All`]; a `scope` that is present and
/// is neither `"session"` nor `"all"` is an error.
fn logout_scope(bytes: &axum::body::Bytes) -> Result<LogoutScope, serde_json::Error> {
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Ok(LogoutScope::All);
    };
    body.get("scope")
        .map_or(Ok(LogoutScope::All), LogoutScope::deserialize)
}

/// The token of an `Authorization: Bearer` header.
fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = raw.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// POST /logout — revoke sign-ins of the token's owner: all of them, or with
/// `"scope": "session"` only the one the token belongs to. The token is read
/// from the body, else from the app's cookie, else it is the access token of the
/// `Authorization` header, whose `sid` names the sign-in. Idempotent and never an
/// oracle. An access token that names no sign-in ends nothing and is told so.
/// In cookie mode a request that succeeded clears the cookie; one that
/// failed keeps it, so that the client can try again, and a refused `scope`
/// changes nothing.
async fn logout(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> axum::response::Response {
    let Ok(scope) = logout_scope(&bytes) else {
        return bad_request("scope must be \"session\" or \"all\"");
    };
    let body_token = body_refresh_token(&bytes).ok().flatten();
    let cookies = state.presented_cookies(&headers);
    let tokens: Vec<&str> = match &body_token {
        Some(token) => vec![token],
        None => cookies.iter().map(|cookie| cookie.token.as_str()).collect(),
    };
    if let (true, Some(access)) = (tokens.is_empty(), bearer_token(&headers)) {
        let everywhere = matches!(scope, LogoutScope::All);
        match state.auth.logout_by_access_token(access, everywhere).await {
            Ok(AccessTokenLogout::Ended(_)) => {}
            Ok(AccessTokenLogout::NamesNoSignIn) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "error": "Nothing was signed out: this access token does not name its sign-in. Send the refresh token.",
                        "code": "SIGN_IN_NOT_NAMED",
                    })),
                )
                    .into_response();
            }
            Err(err) => return logout_failed(&err),
        }
    }
    for (position, token) in tokens.into_iter().enumerate() {
        // The scope is about the first one. A cookie from before the apps had
        // names may lie beside it and be another person's: only that one
        // sign-in ends, so that it cannot come back.
        let revoked = match scope {
            LogoutScope::All if position == 0 => state.auth.logout_everywhere(token).await,
            _ => state.auth.logout_session(token).await,
        };
        // An unknown token logs "out" successfully — logout is idempotent and must
        // not confirm which tokens exist.
        if let Err(err) = revoked {
            return logout_failed(&err);
        }
    }
    let response = accepted("Logged out");
    match &state.cookie_mode {
        Some(mode) => clear_cookies(response, mode, &headers, &cookies),
        None => response,
    }
}

/// `response`, telling the browser to drop its app's cookie and those of `used`.
fn clear_cookies(
    mut response: axum::response::Response,
    mode: &RefreshCookies,
    headers: &HeaderMap,
    used: &[PresentedCookie],
) -> axum::response::Response {
    match mode.clear(headers, used) {
        Ok(cleared) => {
            for cookie in cleared {
                response.headers_mut().append(axum::http::header::SET_COOKIE, cookie);
            }
        }
        // The session is over either way; only the stale cookie stays behind.
        Err(err) => tracing::error!(error = %err, "refresh cookie path cannot be carried in a header; the cookie was not cleared"),
    }
    response
}

fn logout_failed(err: &AuthError) -> axum::response::Response {
    tracing::error!(error = %err, "logout could not revoke");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// POST /verify-email — submit a verification code. Unknown address and wrong
/// code are the SAME 400 (the service enforces it); there is no GET twin.
async fn verify_email(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<VerifyEmailRequest>,
) -> axum::response::Response {
    if let Some(response) = throttle_gate(
        &state.throttle,
        &headers,
        None,
        &req.email,
        VERIFY_IDENTITY_LIMIT,
        VERIFY_IP_LIMIT,
    )
    .await
    {
        return response;
    }

    match state.auth.verify_email(&req.email, &req.code).await {
        Ok(_) => accepted("Email verified"),
        Err(AuthError::Validation(msg)) => bad_request(&msg),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// POST /resend-verification — mail a new verification code, which replaces the
/// old one. Always the same 200: for an unknown or verified address, and within
/// two minutes of the last code, nothing is sent.
async fn resend_verification(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<ResendVerificationRequest>,
) -> axum::response::Response {
    if let Some(response) = throttle_gate(
        &state.throttle,
        &headers,
        Some(RESEND_BUCKET),
        &req.email,
        RESEND_IDENTITY_LIMIT,
        RESEND_IP_LIMIT,
    )
    .await
    {
        return response;
    }

    match state.auth.resend_verification(&req.email).await {
        Ok(()) => accepted("If the address is waiting for verification, a new code has been sent."),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// POST /forgot-password — request a reset email. Always the same 200 (the
/// service performs identical work whether the address exists or not and
/// sends nothing for an existing-but-unregistered address).
async fn forgot_password(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<ForgotPasswordRequest>,
) -> axum::response::Response {
    if let Some(response) = throttle_gate(
        &state.throttle,
        &headers,
        Some(FORGOT_BUCKET),
        &req.email,
        FORGOT_IDENTITY_LIMIT,
        FORGOT_IP_LIMIT,
    )
    .await
    {
        return response;
    }
    if let Some(response) = mail_forms_gate(&state.throttle, &headers, &req.email).await {
        return response;
    }

    match state.auth.forgot_password(&req.email).await {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "message": "If the address is registered, a password reset email has been sent."
            })),
        )
            .into_response(),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// POST /reset-password — consume a reset code for the address it was mailed
/// to. Throttled per address and per client before any code is checked; an
/// unknown address and a wrong, expired or burned code are the SAME 400.
/// Resets revoke every session and every trusted-device key for the account
/// (service-side).
async fn reset_password(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<ResetPasswordRequest>,
) -> axum::response::Response {
    let Some(email) = req.email.as_deref().map(str::trim).filter(|e| !e.is_empty()) else {
        return bad_request("email is required: send the address the reset code was mailed to");
    };
    if let Some(response) = throttle_gate(
        &state.throttle,
        &headers,
        Some(RESET_BUCKET),
        email,
        RESET_IDENTITY_LIMIT,
        RESET_IP_LIMIT,
    )
    .await
    {
        return response;
    }

    match state
        .auth
        .reset_password(email, &req.token, &req.new_password, &req.confirm_password)
        .await
    {
        Ok(()) => accepted("Password has been reset"),
        Err(AuthError::Validation(msg)) => bad_request(&msg),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// POST /change-password — prove the CURRENT password and present the refresh
/// token of the session to keep. Every OTHER session and every outstanding
/// trusted-device key is revoked (service-side, one transaction); the old
/// password is the proof, the token only names the surviving session.
async fn change_password(
    State(state): State<PublicAuthState>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordRequest>,
) -> axum::response::Response {
    // Body token first (the mobile/CLI contract); a browser in cookie mode
    // presents its httpOnly cookie instead.
    let token = req
        .refresh_token
        .clone()
        .or_else(|| state.presented_cookies(&headers).into_iter().next().map(|cookie| cookie.token));
    let Some(token) = token else {
        return bad_request("A refresh token is required");
    };
    let Some(owner) = state.auth.resolve_refresh_token_owner(&token).await else {
        return unauthorized("Invalid email or password");
    };

    match state
        .auth
        .change_password(
            owner.user_id,
            &owner.email,
            &req.current_password,
            &req.new_password,
            &req.confirm_password,
            Some(owner.session_id),
        )
        .await
    {
        Ok(_) => accepted("Password has been changed"),
        Err(AuthError::Validation(msg)) => bad_request(&msg),
        Err(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
