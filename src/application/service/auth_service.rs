//! Authentication application service
//!
//! Orchestrates all authentication workflows: login, register, verify email,
//! password reset, session management, and profile operations.
//!
//! Follows Clean Architecture: handlers delegate here, this service uses
//! repositories for data access and infrastructure services for JWT/email/crypto.

use std::sync::Arc;

use anyhow::Result;
use chrono::{Duration, Utc};
use sqlx::{Acquire, PgPool};
use tracing::{error, info, warn, Instrument};
use uuid::Uuid;

use crate::application::service::auth_throttle::{AuthThrottleService, ThrottleLimit};
use crate::application::service::mfa_policy::{MfaPolicy, MfaSubject, OptionalMfa};
use crate::application::service::mfa_service::{ClientInfo, EnrolmentStart, HeldFor, IssuedChallenge, MfaError, MfaProof, MfaService, ProvenChallenge};
use crate::domain::entity::{DeviceType, Session, SessionEndReason, User, UserDomainEvent, UserStatus};
use crate::domain::mfa::{next_step, SignInStep};
use crate::domain::session_rotation::{in_grace, next_rotation, NewSession, RotationLimits, RotationStep};
use crate::infrastructure::auth::crypto;
use crate::infrastructure::auth::email::AuthEmailService;
use crate::infrastructure::auth::jwt::JwtService;
use crate::infrastructure::messaging::user_created_outbox::stage_user_created_event;
use crate::infrastructure::messaging::EventBus as UserDomainEventBus;
use crate::infrastructure::persistence::{
    EmailVerificationTokenRepository, PasswordResetTokenRepository, SessionRepository,
    UserRepository,
};

// ── Result Types ────────────────────────────────────────────────────────────

/// Result of a successful login or token refresh.
pub struct LoginResult {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
}

/// What a password sign-in leads to.
///
/// A user with an enrolled authenticator never gets tokens from the password
/// alone: the sign-in is held behind a short-lived single-use challenge
/// ([`AuthService::complete_mfa_login`]). A user the host's policy requires to
/// enrol, past their grace period, is held until they enrol
/// ([`AuthService::complete_mfa_enrolment_login`]).
pub enum LoginOutcome {
    /// Signed in. `mfa_enrolment_due` is the end of a running grace period
    /// for a user who must enrol, so the client can ask them to.
    Tokens {
        /// The session's tokens.
        tokens: LoginResult,
        /// When a required enrolment stops being optional.
        mfa_enrolment_due: Option<chrono::DateTime<Utc>>,
    },
    /// The password is right; a code (or backup code) is needed next.
    MfaRequired(IssuedChallenge),
    /// The password is right; the user must enrol an authenticator first.
    MfaEnrolmentRequired(IssuedChallenge),
}

impl LoginOutcome {
    /// The tokens, when the sign-in completed without a second step.
    #[must_use]
    pub fn tokens(self) -> Option<LoginResult> {
        match self {
            Self::Tokens { tokens, .. } => Some(tokens),
            Self::MfaRequired(_) | Self::MfaEnrolmentRequired(_) => None,
        }
    }
}

/// A sign-in completed by enrolling an authenticator: the tokens, and the
/// backup codes, shown this once.
pub struct MfaLoginResult {
    /// The session's tokens.
    pub tokens: LoginResult,
    /// The ten backup codes, in their canonical ten-character form.
    pub backup_codes: Vec<String>,
}

/// Result of a successful registration.
pub struct RegisterResult {
    pub user_id: Uuid,
    pub email: String,
}

/// Result of a successful email verification.
pub struct VerifyEmailResult {
    pub user_id: Uuid,
}

/// User profile data returned by get_profile / update_profile.
pub struct UserProfile {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub full_name: Option<String>,
    pub avatar_url: Option<String>,
    pub roles: Vec<String>,
    pub is_active: bool,
    pub email_verified: bool,
}

/// Input for the register operation.
pub struct RegisterInput {
    pub email: String,
    pub password: String,
    pub confirm_password: String,
    pub first_name: Option<String>,  // Optional, NOT stored in metadata
    pub last_name: Option<String>,   // Optional, NOT stored in metadata
    pub accept_terms: bool,
    pub username: Option<String>,
}

/// Outcome of a registration attempt through the PUBLIC form.
///
/// Deliberately carries no user id, no created/not-created flag, nothing that
/// would let the caller distinguish "the address was newly registered" from
/// "the address already existed": both look identical. This is the only
/// registration surface any public HTTP handler may expose — the raw
/// [`AuthService::register`] keeps its truthful result for internal callers
/// (admin paths, tests) that never render it to an anonymous requester.
#[derive(Debug, PartialEq, Eq)]
pub struct PublicFormAccepted;

/// The active account a refresh token belongs to (see
/// [`AuthService::resolve_refresh_token_owner`]).
pub struct RefreshTokenOwner {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub email: String,
}

/// Without the address, so that a debug log does not hold it.
impl std::fmt::Debug for RefreshTokenOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshTokenOwner")
            .field("session_id", &self.session_id)
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}

/// What a sign-out with an access token did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessTokenLogout {
    /// The session rows ended; none when the token is not valid (any more) or its
    /// sign-in had ended.
    Ended(u64),
    /// The token is valid but carries no `sid`: nothing was ended.
    NamesNoSignIn,
}

// ── Session timeout posture (declared) ─────────────────────────────────────

/// Declared session timeout postures, on the last-activity basis.
///
/// - `absolute` — the hard cap on a session's total lifetime (the `expires_at`
///   stamped at login/refresh). Unchanged from the historical 30 days, now
///   declared instead of implicit.
/// - `idle` — how long a session may go unused. Enforced at token refresh
///   against the session's `last_activity` (falling back to creation time for
///   rows predating activity tracking): a refresh token unused for this long
///   is refused and its session revoked, even if not yet absolutely expired.
pub struct SessionTimeoutPolicy {
    pub absolute: Duration,
    pub idle: Duration,
}

/// The declared posture. Change it here and the behavior follows everywhere;
/// do not sprinkle literals.
pub const SESSION_TIMEOUT_POLICY: SessionTimeoutPolicy = SessionTimeoutPolicy {
    absolute: Duration::days(30),
    idle: Duration::days(7),
};

/// How long a spent refresh token may be presented again by a client that never
/// got the answer, unless the host sets another time
/// ([`AuthService::with_refresh_retry_grace`]). Long enough for a request that
/// timed out and was sent once more.
pub const DEFAULT_REFRESH_RETRY_GRACE: Duration = Duration::seconds(30);

/// The longest retry grace a host can set: within it a stolen spent token still
/// works once, so it must not grow into minutes.
pub const MAX_REFRESH_RETRY_GRACE: Duration = Duration::seconds(60);

/// The one refusal of a refresh token that does not refresh. Unknown, expired,
/// ended and replayed tokens answer alike, so nobody learns which it was.
const REFRESH_REFUSED: &str = "Invalid or expired refresh token";

fn refresh_refused() -> AuthError {
    AuthError::Validation(REFRESH_REFUSED.into())
}

// ── Auth Error ──────────────────────────────────────────────────────────────

/// Auth-specific error type — mapped to HTTP status codes by the presentation layer.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("Invalid email or password")]
    InvalidCredentials,

    #[error("Account is temporarily locked. Please try again later.")]
    AccountLocked,

    #[error("Please verify your email before logging in")]
    EmailNotVerified,

    #[error("Account is {0}")]
    AccountInactive(String),

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    /// A two-factor refusal (its [`MfaError::code`] is the stable code).
    #[error(transparent)]
    Mfa(#[from] MfaError),

    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

// ── Validation Helpers ─────────────────────────────────────────────────────

/// Validate email format using basic RFC 5322 compliant checks.
/// Ensures email has valid structure: local@domain.tld
fn validate_email(raw: &str) -> Result<(), AuthError> {
    let email = raw.trim();

    // Basic structure checks
    if email.is_empty() {
        return Err(AuthError::Validation("Email is required".into()));
    }

    // Must contain exactly one @ symbol
    let at_count = email.matches('@').count();
    if at_count != 1 {
        return Err(AuthError::Validation("Invalid email format".into()));
    }

    let parts: Vec<&str> = email.split('@').collect();
    let local_part = parts[0];
    let domain_part = parts[1];

    // Local part must not be empty
    if local_part.is_empty() {
        return Err(AuthError::Validation("Invalid email format".into()));
    }

    // Domain must have at least one dot and valid structure
    if !domain_part.contains('.') || domain_part.starts_with('.') || domain_part.ends_with('.') {
        return Err(AuthError::Validation("Invalid email format".into()));
    }

    // Domain parts must not be empty
    if domain_part.split('.').any(|part| part.is_empty()) {
        return Err(AuthError::Validation("Invalid email format".into()));
    }

    // The users table refuses any whitespace, around the address too
    if raw.contains(char::is_whitespace) {
        return Err(AuthError::Validation("Invalid email format".into()));
    }

    // Length check (RFC 5321 limits)
    if email.len() > 254 {
        return Err(AuthError::Validation("Email is too long".into()));
    }

    Ok(())
}

/// Validate new password (both new_password and confirm_password match).
/// Enforces minimum 8 characters with at least one letter and one number.
/// The one answer for a reset code that does not redeem: unknown address,
/// wrong, expired, used or burned code alike.
pub const RESET_CODE_REFUSED: &str = "Invalid or expired reset code";

/// Refused reset codes for one address, within [`RESET_FAILURE_WINDOW`], that
/// burn the account's pending codes.
pub const RESET_FAILURES_BEFORE_BURN: i64 = 5;

/// The window the refused reset codes of an address are counted in. Its
/// `max` is not used: the count is compared with [`RESET_FAILURES_BEFORE_BURN`].
const RESET_FAILURE_WINDOW: ThrottleLimit =
    ThrottleLimit::identity_const(RESET_FAILURES_BEFORE_BURN, chrono::TimeDelta::hours(1));

/// Prefix of the refused-code counters, so they never share a bucket with a
/// form's throttle on the same address.
const RESET_FAILURE_BUCKET: &str = "reset-password-refused";

fn validate_new_password(password: &str, confirm: &str) -> Result<(), AuthError> {
    // Length requirement
    if password.len() < 8 {
        return Err(AuthError::Validation(
            "Password must be at least 8 characters".into(),
        ));
    }

    // Must contain at least one letter
    if !password.chars().any(|c| c.is_alphabetic()) {
        return Err(AuthError::Validation(
            "Password must contain at least one letter".into(),
        ));
    }

    // Must contain at least one digit
    if !password.chars().any(|c| c.is_ascii_digit()) {
        return Err(AuthError::Validation(
            "Password must contain at least one number".into(),
        ));
    }

    // Passwords must match
    if password != confirm {
        return Err(AuthError::Validation("Passwords do not match".into()));
    }

    Ok(())
}

/// The longest and shortest username the users table takes.
const USERNAME_LENGTH: std::ops::RangeInclusive<usize> = 3..=50;

/// Random characters that set a derived username apart from a taken one.
const USERNAME_SUFFIX_LENGTH: usize = 6;

/// How many derived usernames are tried before a registration gives up.
const USERNAME_ATTEMPTS: usize = 5;

/// The refusal of a username somebody has.
const USERNAME_TAKEN: &str = "Username already taken";

fn is_username_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
}

fn validate_username(username: &str) -> Result<(), AuthError> {
    if USERNAME_LENGTH.contains(&username.len()) && username.chars().all(is_username_char) {
        return Ok(());
    }
    Err(AuthError::Validation(
        "Username must be 3-50 characters: letters, digits, dot, underscore or hyphen".into(),
    ))
}

/// A username for somebody who chose none, from their email's local part: in
/// lower case, a hyphen for every character a username cannot have, and short
/// enough to take a suffix. `None` when too little is left to be a username.
fn username_from_email(email: &str) -> Option<String> {
    let local_part = email.split('@').next().unwrap_or(email).to_lowercase();
    let name: String = local_part
        .chars()
        .map(|c| if is_username_char(c) { c } else { '-' })
        .take(USERNAME_LENGTH.end() - USERNAME_SUFFIX_LENGTH - 1)
        .collect();
    let name = name.trim_matches('-');
    (!name.is_empty()).then(|| name.to_string())
}

/// `name` with a random suffix, or `user` with one when there is no name.
fn with_random_suffix(name: Option<&str>) -> String {
    let random = Uuid::new_v4().simple().to_string();
    let suffix: String = random.chars().take(USERNAME_SUFFIX_LENGTH).collect();
    format!("{}-{suffix}", name.unwrap_or("user"))
}

/// Validate registration input
fn validate_registration_input(input: &RegisterInput) -> Result<(), AuthError> {
    validate_email(&input.email)?;
    if let Some(username) = &input.username {
        validate_username(username)?;
    }
    validate_new_password(&input.password, &input.confirm_password)?;
    if !input.accept_terms {
        return Err(AuthError::Validation(
            "You must accept the terms of service".into(),
        ));
    }
    Ok(())
}

/// Helper to create metadata with current timestamp
fn now_metadata() -> serde_json::Value {
    let now = Utc::now().to_rfc3339();
    serde_json::json!({
        "created_at": now,
        "updated_at": now,
        "deleted_at": null,
        "created_by": null,
        "updated_by": null,
        "deleted_by": null
    })
}

/// A password hash of the same format as real ones, used ONLY to equalize the
/// cost of the login/register replies for identities that do not exist: an
/// attacker measuring response time must not learn whether an account exists.
/// Verified against, never matched.
fn dummy_password_hash() -> &'static str {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DUMMY.get_or_init(|| {
        crypto::hash_password("timing-equalization-placeholder")
            .unwrap_or_else(|_| "argon2-placeholder".to_string())
    })
}

/// Convert user entity + roles + metadata to UserProfile
fn user_to_profile(
    user: &crate::domain::entity::User,
    roles: Vec<String>,
    raw_metadata: &serde_json::Value,
) -> UserProfile {
    let full_name = {
        let first = raw_metadata
            .get("first_name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let last = raw_metadata
            .get("last_name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let name = format!("{} {}", first, last).trim().to_string();
        if name.is_empty() { None } else { Some(name) }
    };

    UserProfile {
        id: user.id,
        username: user.username.clone(),
        email: user.email.clone(),
        full_name,
        avatar_url: raw_metadata
            .get("avatar_url")
            .and_then(|v| v.as_str())
            .map(String::from),
        roles,
        is_active: user.status == UserStatus::Active,
        email_verified: user.email_verified,
    }
}

// ── Auth Service ────────────────────────────────────────────────────────────

/// Authentication application service.
pub struct AuthService {
    user_repo: Arc<UserRepository>,
    session_repo: Arc<SessionRepository>,
    email_token_repo: Arc<EmailVerificationTokenRepository>,
    password_token_repo: Arc<PasswordResetTokenRepository>,
    jwt: Arc<JwtService>,
    email: Arc<AuthEmailService>,
    db_pool: PgPool,
    /// Optional typed in-process bus for immediate `UserDomainEvent` delivery.
    /// When `None`, in-process publishes are silently dropped (the outbox row is
    /// still staged — the relay delivers it).
    domain_event_bus: Option<Arc<UserDomainEventBus>>,
    /// Two-factor sign-in. Always present: built over the same pool by
    /// default, so no `AuthService` can sign in an enrolled user on a password.
    mfa: Arc<MfaService>,
    /// Who must enrol; [`OptionalMfa`] unless the host sets one.
    mfa_policy: Arc<dyn MfaPolicy>,
    /// Durable counters over the same pool: the refused reset codes per
    /// address, which burn the account's pending code (see
    /// [`AuthService::reset_password`]).
    counters: AuthThrottleService,
    /// See [`AuthService::with_refresh_retry_grace`].
    refresh_retry_grace: Duration,
}

impl AuthService {
    pub fn new(
        user_repo: Arc<UserRepository>,
        session_repo: Arc<SessionRepository>,
        email_token_repo: Arc<EmailVerificationTokenRepository>,
        password_token_repo: Arc<PasswordResetTokenRepository>,
        jwt: Arc<JwtService>,
        email: Arc<AuthEmailService>,
        db_pool: PgPool,
    ) -> Self {
        let mfa = Arc::new(MfaService::new(db_pool.clone()));
        let counters = AuthThrottleService::new(db_pool.clone());
        Self {
            user_repo,
            session_repo,
            email_token_repo,
            password_token_repo,
            jwt,
            email,
            db_pool,
            domain_event_bus: None,
            mfa,
            mfa_policy: Arc::new(OptionalMfa),
            counters,
            refresh_retry_grace: DEFAULT_REFRESH_RETRY_GRACE,
        }
    }

    /// Set how long a spent refresh token may be presented again without being
    /// taken for stolen, from zero (never) to [`MAX_REFRESH_RETRY_GRACE`]; a
    /// time outside that range is moved to its nearer end.
    ///
    /// The retry is answered with a new token that replaces the one that has not
    /// been refreshed with yet, so the sign-in keeps one live token. What it costs: somebody
    /// who stole a token gets the same retry until this time has passed or its
    /// successor is refreshed with. They then hold the sign-in's only live token until
    /// the person's client refreshes with the replaced one, which ends it.
    #[must_use]
    pub fn with_refresh_retry_grace(mut self, grace: Duration) -> Self {
        self.refresh_retry_grace = grace.clamp(Duration::zero(), MAX_REFRESH_RETRY_GRACE);
        self
    }

    /// Use `mfa` for two-factor (to share one configured service, issuer
    /// included, with the enrolment routes).
    #[must_use]
    pub fn with_mfa_service(mut self, mfa: Arc<MfaService>) -> Self {
        self.mfa = mfa;
        self
    }

    /// Set the host's two-factor policy (who must enrol, and by when).
    #[must_use]
    pub fn with_mfa_policy(mut self, policy: Arc<dyn MfaPolicy>) -> Self {
        self.mfa_policy = policy;
        self
    }

    /// The two-factor service this `AuthService` signs in with.
    #[must_use]
    pub fn mfa(&self) -> &Arc<MfaService> {
        &self.mfa
    }

    /// Attach the typed in-process user-event bus (builder style, additive).
    pub fn with_domain_event_bus(mut self, bus: Option<Arc<UserDomainEventBus>>) -> Self {
        self.domain_event_bus = bus;
        self
    }

    /// Publish a user domain event on the in-process bus (fire-and-forget).
    /// If no event bus is configured, the event is silently dropped — identical
    /// semantics to the domain layer's `DefaultAuthenticationService::publish_event`.
    async fn publish_event(&self, event: UserDomainEvent) {
        if let Some(bus) = &self.domain_event_bus {
            if let Err(err) = bus.publish(event).await {
                // Fire-and-forget: the auth action already happened; a lost event is logged, not fatal.
                tracing::warn!(error = %err, "failed to publish a user domain event");
            }
        }
    }

    // ── Login ───────────────────────────────────────────────────────────────

    /// Sign in with a password. Answers the tokens, or the challenge a second
    /// step (or a required enrolment) completes; see [`LoginOutcome`].
    ///
    /// # Errors
    /// [`AuthError::InvalidCredentials`] and the account refusals; a policy
    /// that cannot decide fails the sign-in closed.
    pub async fn login(
        &self,
        email: &str,
        password: &str,
        remember_me: bool,
        client: &ClientInfo,
    ) -> Result<LoginOutcome, AuthError> {
        let user = match self
            .user_repo
            .find_by_email_for_auth(email)
            .await
            .map_err(|e| AuthError::Internal(e))?
        {
            Some(user) => user,
            None => {
                // Unknown identity: burn the same argon2 verification cost a
                // real lookup would spend, so the refusal is timing-identical
                // to a wrong-password refusal for a real account.
                // The result is deliberately unused; black_box keeps the work from being optimised away.
                let _timing_only = std::hint::black_box(crypto::verify_password(password, dummy_password_hash()));
                return Err(AuthError::InvalidCredentials);
            }
        };

        // Check account lock
        if let Some(locked_until) = user.locked_until {
            if locked_until > Utc::now() {
                return Err(AuthError::AccountLocked);
            }
        }

        // Verify password
        let valid = crypto::verify_password(password, &user.password_hash)
            .map_err(|e| AuthError::Internal(e))?;
        if !valid {
            let new_attempts = user.failed_login_attempts + 1;
            let lock_until = if new_attempts >= 5 {
                Some(Utc::now() + Duration::minutes(5))
            } else {
                None
            };
            if let Err(e) = self
                .user_repo
                .increment_failed_attempts(user.id, lock_until)
                .await
            {
                warn!("Failed to increment login attempts for user {}: {}", user.id, e);
            }
            return Err(AuthError::InvalidCredentials);
        }

        // Check email verified
        if !user.email_verified || user.status == UserStatus::PendingVerification {
            return Err(AuthError::EmailNotVerified);
        }

        // Check account active
        if user.status != UserStatus::Active {
            return Err(AuthError::AccountInactive(user.status.to_string()));
        }

        // The second factor: an enrolled user is always challenged; a user
        // the host's policy requires to enrol is held once the grace ends.
        let enrolled = self.mfa.is_enrolled(user.id).await?;
        let requirement = if enrolled {
            crate::domain::mfa::MfaRequirement::Optional
        } else {
            let roles = self.user_repo.lookup_user_roles(user.id).await;
            let subject = MfaSubject { user_id: user.id, email: &user.email, roles: &roles };
            self.mfa_policy
                .requirement(&subject)
                .await
                .map_err(|e| AuthError::Internal(anyhow::anyhow!(e)))?
        };
        match next_step(enrolled, requirement, Utc::now()) {
            SignInStep::SecondFactor => {
                let held = self.mfa.second_factor(user.id).await?;
                let challenge = self.hold_sign_in(&user, held, remember_me, client).await?;
                info!("User {} passed the password step; a second factor is required", user.id);
                Ok(LoginOutcome::MfaRequired(challenge))
            }
            SignInStep::Enrolment => {
                let challenge = self.hold_sign_in(&user, HeldFor::Enrolment, remember_me, client).await?;
                info!("User {} passed the password step; two-factor enrolment is required", user.id);
                Ok(LoginOutcome::MfaEnrolmentRequired(challenge))
            }
            SignInStep::Tokens { enrolment_due } => {
                let tokens = self.issue_tokens(&user, remember_me, None).await?;
                Ok(LoginOutcome::Tokens { tokens, mfa_enrolment_due: enrolment_due })
            }
        }
    }

    /// Complete a sign-in held for its second step, with a code or a backup
    /// code. The challenge is single use and allows a few attempts.
    ///
    /// # Errors
    /// [`AuthError::Mfa`] for a refused code or a dead challenge; the account
    /// refusals when the account changed since the password step.
    pub async fn complete_mfa_login(
        &self,
        mfa_token: &str,
        proof: &MfaProof,
        client: &ClientInfo,
    ) -> Result<LoginResult, AuthError> {
        let proven = self.mfa.prove_sign_in_challenge(mfa_token, proof, client).await?;
        let user = self.signable_account(proven.user_id).await?;
        self.issue_tokens(&user, proven.remember_me, Some(&proven)).await
    }

    /// Start enrolment for a sign-in held until the user enrols.
    ///
    /// # Errors
    /// [`AuthError::Mfa`] for a dead challenge or an enrolment refusal.
    pub async fn start_mfa_enrolment_login(&self, mfa_token: &str, client: &ClientInfo) -> Result<EnrolmentStart, AuthError> {
        Ok(self.mfa.start_challenged_enrolment(mfa_token, client).await?)
    }

    /// Confirm that enrolment with the first code, completing the sign-in.
    /// Answers the tokens and the backup codes (this once).
    ///
    /// # Errors
    /// [`AuthError::Mfa`] for a refused code or a dead challenge; the account
    /// refusals when the account changed since the password step.
    pub async fn complete_mfa_enrolment_login(
        &self,
        mfa_token: &str,
        code: &str,
        client: &ClientInfo,
    ) -> Result<MfaLoginResult, AuthError> {
        let (proven, codes) = self.mfa.prove_enrolment_challenge(mfa_token, code, client).await?;
        let user = self.signable_account(proven.user_id).await?;
        let tokens = self.issue_tokens(&user, proven.remember_me, Some(&proven)).await?;
        Ok(MfaLoginResult { tokens, backup_codes: codes.iter().map(|c| c.as_str().to_string()).collect() })
    }

    /// Re-read the account a held sign-in is for: one locked, deactivated or
    /// deleted while the challenge was open signs in no further.
    async fn signable_account(&self, user_id: Uuid) -> Result<User, AuthError> {
        let user = self
            .user_repo
            .find_by_id_for_auth(user_id)
            .await
            .map_err(AuthError::Internal)?
            .ok_or(AuthError::InvalidCredentials)?;
        if user.locked_until.is_some_and(|until| until > Utc::now()) {
            return Err(AuthError::AccountLocked);
        }
        if user.status != UserStatus::Active {
            return Err(AuthError::AccountInactive(user.status.to_string()));
        }
        Ok(user)
    }

    /// Take the lock that ends sessions and check that the account is still as
    /// the sign-in found it: there, with the same password, and active.
    async fn lock_signable(conn: &mut sqlx::PgConnection, user: &User) -> Result<User, AuthError> {
        let current = UserRepository::lock_for_sessions(conn, user.id)
            .await
            .map_err(AuthError::Internal)?
            .filter(|current| !current.is_deleted() && current.password_hash == user.password_hash)
            .ok_or(AuthError::InvalidCredentials)?;
        if current.status != UserStatus::Active {
            return Err(AuthError::AccountInactive(current.status.to_string()));
        }
        Ok(current)
    }

    /// Hold a sign-in that passed its password step for a second one. Under the
    /// account lock, so an ending that commits later finds the challenge and
    /// closes it, and one that committed earlier is seen here.
    async fn hold_sign_in(
        &self,
        user: &User,
        held: HeldFor,
        remember_me: bool,
        client: &ClientInfo,
    ) -> Result<IssuedChallenge, AuthError> {
        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        Self::lock_signable(&mut tx, user).await?;
        let challenge =
            MfaService::open_challenge_on(&mut tx, user.id, held, remember_me, client).await?;
        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        Ok(challenge)
    }

    /// Open a session and sign its tokens: the last step of every sign-in.
    ///
    /// `user` is the account as the sign-in checked it. The account may have
    /// changed since, so under the lock that ends sessions it must still be
    /// active and have the same password: a sign-in that began before a password
    /// reset or a suspension opens no session after it. A sign-in that was held
    /// for a second step closes its `challenge` in the same transaction, so an
    /// ending that closed the challenge first leaves nothing to sign in with.
    async fn issue_tokens(
        &self,
        user: &User,
        remember_me: bool,
        challenge: Option<&ProvenChallenge>,
    ) -> Result<LoginResult, AuthError> {
        let roles = self.user_repo.lookup_user_roles(user.id).await;
        let refresh_token = crypto::generate_refresh_token();
        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        let current = Self::lock_signable(&mut tx, user).await?;
        UserRepository::record_successful_login_on_tx(&mut tx, user.id)
            .await
            .map_err(AuthError::Internal)?;
        if let Some(challenge) = challenge {
            MfaService::complete_on_tx(&mut tx, challenge).await?;
        }

        // The first row of a sign-in names its family.
        let id = Uuid::new_v4();
        let session = SessionRepository::open_on_tx(
            &mut tx,
            &NewSession {
                id,
                family_id: id,
                user_id: user.id,
                token_hash: &crypto::hash_token(&refresh_token),
                expires_at: Utc::now() + SESSION_TIMEOUT_POLICY.absolute,
                device_type: DeviceType::Unknown,
                remember_me,
                metadata: &now_metadata(),
            },
        )
        .await
        .map_err(AuthError::Internal)?;
        let tokens = self.sign_and_commit(tx, &current, &roles, &session, refresh_token).await?;

        info!("User {} logged in", user.id);
        Ok(tokens)
    }

    /// Sign the access token of `session` and commit the transaction that
    /// opened it. In this order the token is never younger than the moment the
    /// lock is released, so an ending that waited for it is always the later one.
    async fn sign_and_commit(
        &self,
        tx: sqlx::Transaction<'_, sqlx::Postgres>,
        user: &User,
        roles: &[String],
        session: &Session,
        refresh_token: String,
    ) -> Result<LoginResult, AuthError> {
        let (access_token, expires_in) = self
            .jwt
            .generate_session_access_token(
                &user.id.to_string(),
                &user.email,
                roles,
                session.family_id,
            )
            .map_err(AuthError::Internal)?;
        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        Ok(LoginResult { access_token, refresh_token, expires_in })
    }

    // ── Register ────────────────────────────────────────────────────────────

    pub async fn register(&self, input: RegisterInput) -> Result<RegisterResult, AuthError> {
        // Validate input using extracted helper
        validate_registration_input(&input)?;

        // Check existing email
        if self
            .user_repo
            .email_exists(&input.email)
            .await
            .unwrap_or(false)
        {
            return Err(AuthError::Conflict("Email already registered".into()));
        }

        // Hash password
        let password_hash =
            crypto::hash_password(&input.password).map_err(|e| AuthError::Internal(e))?;

        // Build metadata WITHOUT first_name and last_name
        let metadata = now_metadata();
        let registered_at = Utc::now();

        // Transaction: user + verification token + UserCreated outbox row
        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        let user_id = match &input.username {
            Some(chosen) => {
                create_user_in_transaction(&mut tx, chosen, &input.email, &password_hash, &metadata)
                    .await?
            }
            None => {
                create_user_with_derived_username(&mut tx, &input.email, &password_hash, &metadata)
                    .await?
            }
        };

        // Generate OTP
        let otp = crypto::generate_otp();
        let otp_hash = crypto::hash_token(&otp);
        let token_expires = Utc::now() + Duration::minutes(30);
        let token_metadata = now_metadata();

        sqlx::query(
            "INSERT INTO sapiens.email_verification_tokens \
             (user_id, token, email, token_type, expires_at, status, metadata) \
             VALUES ($1, $2, $3, 'account_creation', $4, 'pending', $5)",
        )
        .bind(user_id)
        .bind(&otp_hash)
        .bind(&input.email)
        .bind(token_expires)
        .bind(&token_metadata)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            error!("Failed to store verification token: {}", e);
            AuthError::Internal(e.into())
        })?;

        // Stage the UserCreated domain event in the SAME transaction as the user row and
        // the verification token, so the registration and its event commit atomically — a
        // crash between commit and delivery cannot drop the event, and a rolled-back
        // registration never emits one. The relay drains the outbox row at-least-once.
        stage_user_created_event(&mut *tx, user_id, registered_at)
            .await
            .map_err(|e| {
                error!("Failed to stage UserCreated outbox event: {}", e);
                AuthError::Internal(e.into())
            })?;

        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        // Publish user created event (post-commit, in-process convenience delivery;
        // silently dropped when no bus is wired — the outbox row is the durable record)
        self.publish_event(UserDomainEvent::Created {
            user_id: user_id.to_string(),
            occurred_at: registered_at,
        })
        .await;

        // The mail goes out after the answer: a slow mail server must not tell a caller of the
        // public form that the address was new.
        let (email, to) = (self.email.clone(), input.email.clone());
        after_the_answer(async move { email.send_verification_email(&to, &otp).await });

        Ok(RegisterResult {
            user_id,
            email: input.email,
        })
    }

    // ── Register (public form) ─────────────────────────────────────────────

    /// Registration through the public form: the de-oracled surface.
    ///
    /// Returns the SAME [`PublicFormAccepted`] outcome whether the address was
    /// newly registered or already existed. Duplicate addresses additionally
    /// burn the same password-hash cost a real registration would, so the
    /// reply is timing-equalized too. Only input-SHAPE problems (malformed
    /// address, weak password, terms not accepted) are refused — those depend
    /// on the submission, not on whether an identity exists, so they reveal
    /// nothing about the account table.
    ///
    /// A chosen username that is taken is refused, whether or not the address
    /// is known, so that refusal reveals the username and never the address.
    ///
    /// Email delivery follows the same posture as `forgot_password` /
    /// `resend_verification`: an already-registered address gets no second
    /// email from this path, but the caller cannot tell.
    pub async fn register_via_public_form(
        &self,
        input: RegisterInput,
    ) -> Result<PublicFormAccepted, AuthError> {
        validate_registration_input(&input)?;

        // Before the address is looked at: the refusal must not depend on it.
        self.refuse_taken_username(input.username.as_deref()).await?;

        if self
            .user_repo
            .email_exists(&input.email)
            .await
            .unwrap_or(false)
        {
            // Existing identity: equalize the cost of the reply, then answer
            // exactly as a successful registration would.
            // The result is deliberately unused; black_box keeps the work from being optimised away.
            let _timing_only = std::hint::black_box(crypto::hash_password(&input.password));
            return Ok(PublicFormAccepted);
        }

        let chosen = input.username.clone();
        match self.register(input).await {
            Ok(_) => Ok(PublicFormAccepted),
            // The race window between the pre-checks and the insert lands here:
            // a username taken meanwhile is refused as above, and a duplicate
            // address is indistinguishable from success, on purpose.
            Err(AuthError::Conflict(_)) => {
                self.refuse_taken_username(chosen.as_deref()).await?;
                Ok(PublicFormAccepted)
            }
            Err(e) => Err(e),
        }
    }

    async fn refuse_taken_username(&self, chosen: Option<&str>) -> Result<(), AuthError> {
        let Some(username) = chosen else { return Ok(()) };
        if self.user_repo.username_exists(username).await.map_err(AuthError::Internal)? {
            return Err(AuthError::Conflict(USERNAME_TAKEN.into()));
        }
        Ok(())
    }


    // ── Verify Email ────────────────────────────────────────────────────────

    pub async fn verify_email(
        &self,
        email: &str,
        otp: &str,
    ) -> Result<VerifyEmailResult, AuthError> {
        let token_row = self
            .email_token_repo
            .find_pending_by_email(email)
            .await
            .map_err(|e| AuthError::Internal(e))?
            // Unknown address and wrong code are the SAME failure on this
            // surface: a probe must not learn that an address has a pending
            // verification. (Expired / capped tokens below still say so — a
            // requester who can hit those states already holds a real code's
            // context, and the operational message matters to them.)
            .ok_or_else(|| AuthError::Validation("Invalid verification code".into()))?;

        // Check expiry
        if token_row.expires_at < Utc::now() {
            if let Err(e) = self
                .email_token_repo
                .update_token_status(token_row.id, "expired")
                .await
            {
                warn!("Failed to mark token {} as expired: {}", token_row.id, e);
            }
            return Err(AuthError::Validation(
                "Verification code has expired. Please request a new one.".into(),
            ));
        }

        // Increment attempts
        let new_attempts = self
            .email_token_repo
            .increment_attempts(token_row.id)
            .await
            .unwrap_or(token_row.attempts + 1);

        if new_attempts > token_row.max_attempts {
            if let Err(e) = self
                .email_token_repo
                .update_token_status(token_row.id, "revoked")
                .await
            {
                warn!("Failed to revoke token {} after max attempts: {}", token_row.id, e);
            }
            return Err(AuthError::Validation(
                "Too many attempts. Please request a new verification code.".into(),
            ));
        }

        // Constant-time compare
        let input_hash = crypto::hash_token(otp.trim());
        if !crypto::constant_time_eq(&input_hash, &token_row.token) {
            return Err(AuthError::Validation("Invalid verification code".into()));
        }

        // Transaction: mark token verified + activate user
        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        sqlx::query(
            "UPDATE sapiens.email_verification_tokens \
             SET status = 'verified', verified_at = NOW() WHERE id = $1",
        )
        .bind(token_row.id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.into()))?;

        // Verifying the address activates only an account awaiting verification. A suspended
        // or deactivated account keeps its status: only an administrator's verb restores it.
        // A deleted account is not touched, and its code answers as an unknown one does.
        let verified = sqlx::query(
            "UPDATE users SET email_verified = true, \
             status = CASE WHEN status = 'pending_verification' THEN 'active' ELSE status END \
             WHERE id = $1 AND metadata->>'deleted_at' IS NULL",
        )
            .bind(token_row.user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        if verified.rows_affected() == 0 {
            return Err(AuthError::Validation("Invalid verification code".into()));
        }

        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        info!("Email verified for user {}", token_row.user_id);

        Ok(VerifyEmailResult {
            user_id: token_row.user_id,
        })
    }

    // ── Resend Verification ─────────────────────────────────────────────────

    /// Mail a new verification code to an address that still has to be verified.
    ///
    /// Answers the same, and as fast, whatever the address is: the answer waits only for the
    /// lookup of the account. The code is stored and mailed after it, and a failure of either is
    /// logged. A process that stops in between mails nothing, and the person asks again.
    ///
    /// # Errors
    /// None today.
    pub async fn resend_verification(&self, email: &str) -> Result<(), AuthError> {
        let Some(user) = self.account_to_mail(email).await else {
            return Ok(());
        };
        if user.email_verified {
            return Ok(());
        }
        let (tokens, mailer) = (self.email_token_repo.clone(), self.email.clone());
        let to = email.to_string();
        after_the_answer(async move { mail_new_verification_code(&tokens, &mailer, user.id, &to).await });
        Ok(())
    }

    /// The account of an address that asks for a mail. A failed lookup is answered like an unknown
    /// address, never telling which accounts exist, but is logged.
    async fn account_to_mail(&self, email: &str) -> Option<User> {
        self.user_repo
            .find_by_email_for_auth(email)
            .await
            .inspect_err(|err| tracing::warn!(error = %err, "user lookup by email failed"))
            .ok()
            .flatten()
    }

    // ── Refresh Token ───────────────────────────────────────────────────────

    /// Exchange a refresh token for the next one, and a new access token.
    ///
    /// The exchange and every ending of a session run under the same lock, the
    /// account row, so one of them always sees the other's result: a token
    /// leaves at most one live successor, and none at all once an ending has
    /// committed. An account that is not active refreshes nothing.
    ///
    /// A spent token presented again ends the whole sign-in, as the mark of a
    /// stolen one, unless it comes within the retry grace and its successor has
    /// not been refreshed with ([`AuthService::with_refresh_retry_grace`]).
    ///
    /// # Errors
    /// [`AuthError::Validation`] for a token that does not refresh, whatever the
    /// reason; [`AuthError::Internal`] when the database fails, also when it
    /// fails to end the sign-in of a replayed or run-out token.
    pub async fn refresh_token(&self, token: &str) -> Result<LoginResult, AuthError> {
        let token_hash = crypto::hash_token(token);
        let user_id = self
            .session_repo
            .owner_of_token_hash(&token_hash)
            .await
            .map_err(AuthError::Internal)?
            .ok_or_else(refresh_refused)?;
        // Read before the transaction opens: under the lock it would wait for a
        // second connection of the same pool.
        let roles = self.user_repo.lookup_user_roles(user_id).await;

        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        let user = UserRepository::lock_for_sessions(&mut tx, user_id)
            .await
            .map_err(AuthError::Internal)?
            .filter(|user| !user.is_deleted() && user.status == UserStatus::Active)
            .ok_or_else(refresh_refused)?;
        let (presented, successor, now) =
            SessionRepository::read_for_rotation(&mut tx, &token_hash)
                .await
                .map_err(AuthError::Internal)?
                .ok_or_else(refresh_refused)?;

        let limits = RotationLimits {
            idle: SESSION_TIMEOUT_POLICY.idle,
            retry_grace: self.refresh_retry_grace,
        };
        let spend = match next_rotation(&presented, successor.as_ref(), limits, now) {
            RotationStep::Rotate => presented.id,
            RotationStep::ReplaceUnseen { successor } => {
                warn!(
                    "A spent refresh token of user {user_id} was retried within the grace; sign-in {} got another token",
                    presented.family_id
                );
                successor
            }
            RotationStep::RanOut(reason) => {
                Self::end_refused_sign_in(tx, &presented, reason).await?;
                return Err(match reason {
                    SessionEndReason::IdleTimeout => {
                        AuthError::Validation("Session expired due to inactivity".into())
                    }
                    _ => refresh_refused(),
                });
            }
            RotationStep::Replay => {
                let ended =
                    Self::end_refused_sign_in(tx, &presented, SessionEndReason::Replayed).await?;
                if ended > 0 {
                    warn!(
                        "A spent refresh token of user {user_id} was presented again; sign-in {} ended",
                        presented.family_id
                    );
                }
                return Err(refresh_refused());
            }
        };

        // The successor carries the sign-in's own device posture (a web login
        // must not mutate into a 'mobile' row at its first reload) and its
        // persistence choice.
        let refresh_token = crypto::generate_refresh_token();
        let next_id = Uuid::new_v4();
        if !SessionRepository::supersede_on_tx(&mut tx, spend, next_id)
            .await
            .map_err(AuthError::Internal)?
        {
            return Err(refresh_refused());
        }
        if spend != presented.id {
            SessionRepository::repoint_on_tx(&mut tx, user_id, spend, next_id)
                .await
                .map_err(AuthError::Internal)?;
        }
        let session = SessionRepository::open_on_tx(
            &mut tx,
            &NewSession {
                id: next_id,
                family_id: presented.family_id,
                user_id,
                token_hash: &crypto::hash_token(&refresh_token),
                expires_at: Utc::now() + SESSION_TIMEOUT_POLICY.absolute,
                device_type: presented.device_type,
                remember_me: presented.remember_me,
                metadata: &now_metadata(),
            },
        )
        .await
        .map_err(AuthError::Internal)?;
        self.sign_and_commit(tx, &user, &roles, &session, refresh_token).await
    }

    /// End the sign-in of a refused refresh token and commit. A failure is the
    /// caller's failure: answering a plain refusal would leave a sign-in that is
    /// taken for stolen alive, with nobody told.
    async fn end_refused_sign_in(
        mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
        presented: &Session,
        reason: SessionEndReason,
    ) -> Result<u64, AuthError> {
        let ended = SessionRepository::end_family_on_tx(
            &mut tx,
            presented.user_id,
            presented.family_id,
            reason,
        )
        .await
        .map_err(AuthError::Internal)?;
        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        Ok(ended)
    }

    // ── Logout ──────────────────────────────────────────────────────────────

    /// Does the session a refresh token names carry keep-me-signed-in? The
    /// cookie layer asks after a successful refresh, to shape the rotated
    /// Set-Cookie: a remembered family keeps its Max-Age on every rotation.
    /// Anything unknown is not remembered (fail to the session cookie).
    pub async fn is_remembered(&self, token: &str) -> bool {
        self.session_repo
            .find_by_token_hash(&crypto::hash_token(token))
            .await
            .map(|session| session.map(|s| s.remember_me).unwrap_or(false))
            .unwrap_or(false)
    }

    /// End the one sign-in a refresh token belongs to: its whole rotation
    /// family, so no older or newer token of that sign-in keeps working, while
    /// the account's other sign-ins stay alive.
    ///
    /// A token already rotated away still names its family, so a client that
    /// lost a rotation answer does not leave the successor alive. An unknown
    /// token ends nothing and is not an error.
    ///
    /// # Errors
    ///
    /// [`AuthError::Internal`] when the session cannot be read or revoked.
    pub async fn logout_session(&self, token: &str) -> Result<u64, AuthError> {
        let Some((user_id, family_id)) = self
            .session_repo
            .sign_in_of_token_hash(&crypto::hash_token(token))
            .await
            .map_err(AuthError::Internal)?
        else {
            return Ok(0);
        };
        let count = self
            .session_repo
            .end_family(family_id, SessionEndReason::SignedOut)
            .await
            .map_err(AuthError::Internal)?;

        info!(
            "User {} logged out of one sign-in, {} sessions revoked",
            user_id, count
        );
        Ok(count)
    }

    /// End every sign-in of an account.
    ///
    /// # Errors
    ///
    /// [`AuthError::Internal`] when the sessions cannot be revoked.
    pub async fn logout(&self, user_id: Uuid) -> Result<u64, AuthError> {
        let count = self
            .session_repo
            .end_all_for_user(user_id, SessionEndReason::SignedOutEverywhere)
            .await
            .map_err(|e| AuthError::Internal(e))?;

        info!("User {} logged out, {} sessions revoked", user_id, count);
        Ok(count)
    }

    /// End every sign-in of the account a refresh token belongs to.
    ///
    /// A token rotated away moments ago still counts while its sign-in is live:
    /// a refresh in another tab, or one whose answer was lost, must not turn
    /// "sign out everywhere" into nothing. One rotated away longer ago than the
    /// retry grace may be anybody's, so it ends its own sign-in and no other.
    /// Any other token ends nothing and is not an error.
    ///
    /// # Errors
    ///
    /// [`AuthError::Internal`] when the sessions cannot be read or ended.
    pub async fn logout_everywhere(&self, token: &str) -> Result<u64, AuthError> {
        let Some((user_id, spent_at, now)) = self
            .session_repo
            .owner_of_live_sign_in(&crypto::hash_token(token))
            .await
            .map_err(AuthError::Internal)?
        else {
            return Ok(0);
        };
        if spent_at.is_none_or(|at| in_grace(at, self.refresh_retry_grace, now)) {
            self.logout(user_id).await
        } else {
            self.logout_session(token).await
        }
    }

    /// Sign out with an access token alone: the sign-in its `sid` names, or with
    /// `everywhere` every sign-in of the account while that one is live.
    ///
    /// A token without `sid` ends nothing. It may be older than the last password
    /// reset, so it can neither name one sign-in nor speak for all of them. One
    /// that is not valid ends nothing either and is not an error, as for
    /// [`Self::logout_session`].
    ///
    /// # Errors
    ///
    /// [`AuthError::Internal`] when the sessions cannot be read or ended.
    pub async fn logout_by_access_token(
        &self,
        access_token: &str,
        everywhere: bool,
    ) -> Result<AccessTokenLogout, AuthError> {
        let Ok(claims) = self.jwt.validate_token(access_token) else {
            return Ok(AccessTokenLogout::Ended(0));
        };
        let Some(family_id) = claims.sid else {
            return Ok(AccessTokenLogout::NamesNoSignIn);
        };
        let live_owner = self
            .session_repo
            .owner_of_live_family(family_id)
            .await
            .map_err(AuthError::Internal)?;
        let ended = match live_owner {
            Some(owner) if owner.to_string() == claims.sub => {
                if everywhere {
                    self.logout(owner).await?
                } else {
                    self.session_repo
                        .end_family(family_id, SessionEndReason::SignedOut)
                        .await
                        .map_err(AuthError::Internal)?
                }
            }
            _ => 0,
        };
        Ok(AccessTokenLogout::Ended(ended))
    }

    /// Resolve the active session a refresh token belongs to, for callers that
    /// keep exactly one session alive across a password change.
    ///
    /// Returns `None` for anything other than an ACTIVE session OWNED BY
    /// `user_id` — an unknown, revoked, expired, or someone else's token keeps
    /// nothing. Read-only: unlike [`AuthService::refresh_token`] this never
    /// rotates the token it looked at.
    pub async fn session_id_for_refresh_token(
        &self,
        user_id: Uuid,
        token: &str,
    ) -> Option<Uuid> {
        let hash = crypto::hash_token(token);
        let session = self
            .session_repo
            .find_active_by_token_hash(&hash)
            .await
            .inspect_err(|err| tracing::warn!(error = %err, "refresh session lookup failed"))
            .ok()??;
        (session.user_id == user_id).then_some(session.id)
    }

    /// The owning account of an active refresh token, without rotating
    /// anything. The gated public auth router uses this to identify the
    /// requester of a password change: the presented refresh token names the
    /// ONE session that survives it.
    ///
    /// Returns `None` for unknown, revoked or expired tokens — an unauthenticated
    /// caller learns nothing about which token shapes exist.
    pub async fn resolve_refresh_token_owner(
        &self,
        token: &str,
    ) -> Option<RefreshTokenOwner> {
        let hash = crypto::hash_token(token);
        let session = self
            .session_repo
            .find_active_by_token_hash(&hash)
            .await
            .inspect_err(|err| tracing::warn!(error = %err, "refresh session lookup failed"))
            .ok()??;
        let user = self
            .user_repo
            .find_by_id(&session.user_id.to_string())
            .await
            .inspect_err(|err| tracing::warn!(error = %err, "refresh token owner lookup failed"))
            .ok()
            .flatten()?;
        Some(RefreshTokenOwner {
            session_id: session.id,
            user_id: session.user_id,
            email: user.email,
        })
    }

    // ── Forgot Password ─────────────────────────────────────────────────────

    /// Mail a code that sets a new password to an address that has an account.
    ///
    /// Answers the same, and as fast, whatever the address is: the answer waits only for the
    /// lookup of the account. The code is stored and mailed after it, and a failure of either is
    /// logged. A process that stops in between mails nothing, and the person asks again.
    ///
    /// # Errors
    /// None today.
    pub async fn forgot_password(&self, email: &str) -> Result<(), AuthError> {
        let Some(user) = self.account_to_mail(email).await else {
            return Ok(());
        };
        let (tokens, mailer) = (self.password_token_repo.clone(), self.email.clone());
        let to = email.to_string();
        after_the_answer(async move { mail_new_reset_code(&tokens, &mailer, user.id, &to).await });
        Ok(())
    }

    // ── Reset Password ──────────────────────────────────────────────────────

    /// Set a new password with the code [`AuthService::forgot_password`]
    /// mailed to `email`.
    ///
    /// The code is looked up for the account `email` names, never by its hash
    /// alone: a code is six digits, so an unscoped lookup would let a guessed
    /// code take over whichever account has one pending. Every refused code
    /// for an address counts; at [`RESET_FAILURES_BEFORE_BURN`] refusals in a
    /// window the account's pending codes are burned, so even the right code
    /// is refused until a new one is requested.
    ///
    /// An unknown address, a wrong code, an expired code and a burned code all
    /// answer the same [`RESET_CODE_REFUSED`], and the unknown address does
    /// the same work, so the answer reveals nothing about which accounts exist.
    ///
    /// On success every session and every trusted-device key of the account
    /// is revoked.
    ///
    /// # Errors
    /// [`AuthError::Validation`] for a password the rules refuse or a refused
    /// code; [`AuthError::Internal`] for a database failure.
    pub async fn reset_password(
        &self,
        email: &str,
        token: &str,
        new_password: &str,
        confirm_password: &str,
    ) -> Result<(), AuthError> {
        validate_new_password(new_password, confirm_password)?;

        let email = email.trim();
        let token_hash = crypto::hash_token(token.trim());

        // An unknown address looks a code up for the nil account, which owns
        // none: the same queries run either way.
        let user_id = self
            .user_repo
            .find_by_email_for_auth(email)
            .await
            .map_err(AuthError::Internal)?
            .map_or(Uuid::nil(), |user| user.id);

        let token_row = self
            .password_token_repo
            .find_valid_for_user(user_id, &token_hash)
            .await
            .map_err(AuthError::Internal)?;

        let Some(token_row) = token_row else {
            self.count_refused_reset(email, user_id).await?;
            return Err(AuthError::Validation(RESET_CODE_REFUSED.into()));
        };

        let password_hash =
            crypto::hash_password(new_password).map_err(|e| {
                error!("Password hash failed during reset: {}", e);
                AuthError::Internal(e)
            })?;

        // Transaction: update password + mark token used + invalidate sessions
        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        UserRepository::lock_for_sessions(&mut tx, token_row.user_id)
            .await
            .map_err(AuthError::Internal)?;

        sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
            .bind(&password_hash)
            .bind(token_row.user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        // Under the account lock: of two requests with one code, the second finds
        // it used. An older or newer mail's code must not change the password once
        // more, so all of them are spent.
        let spent = sqlx::query(
            "UPDATE sapiens.password_reset_tokens SET is_used = true, used_at = NOW() \
             WHERE id = $1 AND is_used = false",
        )
        .bind(token_row.id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.into()))?;
        if spent.rows_affected() == 0 {
            return Err(AuthError::Validation(RESET_CODE_REFUSED.into()));
        }
        PasswordResetTokenRepository::invalidate_unused_on_tx(&mut tx, token_row.user_id)
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        SessionRepository::end_all_for_user_on_tx(
            &mut tx,
            token_row.user_id,
            SessionEndReason::CredentialsChanged,
        )
        .await
        .map_err(AuthError::Internal)?;

        // A password reset also kills every trusted-device key for the account.
        sqlx::query(
            "UPDATE sapiens.device_trust_keys SET revoked_at = NOW() \
             WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(token_row.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.into()))?;

        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        info!("Password reset for user {}", token_row.user_id);

        // Send confirmation email
        if let Ok(Some(user)) = self.user_repo.find_by_id(&token_row.user_id.to_string()).await {
            self.email.send_password_changed_email(&user.email).await;
        }

        Ok(())
    }

    /// Count one refused reset code for `email`; at
    /// [`RESET_FAILURES_BEFORE_BURN`] refusals burn the pending codes of
    /// `user_id` (the nil id for an unknown address, which owns none).
    async fn count_refused_reset(&self, email: &str, user_id: Uuid) -> Result<(), AuthError> {
        let refusals = self
            .counters
            .record(RESET_FAILURE_WINDOW, &format!("{RESET_FAILURE_BUCKET}:{email}"))
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        if refusals >= RESET_FAILURES_BEFORE_BURN {
            let burned = self
                .password_token_repo
                .invalidate_unused(user_id)
                .await
                .map_err(AuthError::Internal)?;
            if burned > 0 {
                warn!(
                    "Burned {} pending password reset code(s) for user {} after {} refused codes",
                    burned, user_id, refusals
                );
            }
        }
        Ok(())
    }

    // ── Change Password (protected) ─────────────────────────────────────────

    /// Change the password of the authenticated user.
    ///
    /// Revokes every OTHER active session (`keep_session` survives — the
    /// device that just proved the OLD password keeps its own session) and
    /// every outstanding trusted-device key: a password rotation kills all
    /// remembered devices, not just the one that asked. Pass `None` to revoke
    /// all sessions including the caller's (the reset-password posture).
    pub async fn change_password(
        &self,
        user_id: Uuid,
        user_email: &str,
        current_password: &str,
        new_password: &str,
        confirm_password: &str,
        keep_session: Option<Uuid>,
    ) -> Result<(), AuthError> {
        validate_new_password(new_password, confirm_password)?;

        let user = self
            .user_repo
            .find_by_id(&user_id.to_string())
            .await
            .map_err(|e| AuthError::Internal(e))?
            .ok_or_else(|| AuthError::NotFound("User not found".into()))?;

        let valid = crypto::verify_password(current_password, &user.password_hash)
            .map_err(|e| AuthError::Internal(e))?;
        if !valid {
            return Err(AuthError::Validation(
                "Current password is incorrect".into(),
            ));
        }

        let new_hash = crypto::hash_password(new_password).map_err(|e| AuthError::Internal(e))?;

        // Transaction: update password + spend the open reset codes + invalidate
        // other sessions + revoke trusted-device keys. All of it lands
        // atomically — a password change can never commit with a remembered
        // device, a stolen session or a code from an earlier mail still alive.
        let mut tx = self
            .db_pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;
        UserRepository::lock_for_sessions(&mut tx, user_id)
            .await
            .map_err(AuthError::Internal)?;

        // Only while the password is still the one that was proven: a reset that
        // committed meanwhile must not be undone by somebody who knew the old one.
        let changed =
            sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2 AND password_hash = $3")
                .bind(&new_hash)
                .bind(user_id)
                .bind(&user.password_hash)
                .execute(&mut *tx)
                .await
                .map_err(|e| AuthError::Internal(e.into()))?;
        if changed.rows_affected() == 0 {
            return Err(AuthError::Validation(
                "Current password is incorrect".into(),
            ));
        }

        PasswordResetTokenRepository::invalidate_unused_on_tx(&mut tx, user_id)
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        let reason = SessionEndReason::CredentialsChanged;
        match keep_session {
            Some(keep) => SessionRepository::end_others_on_tx(&mut tx, user_id, keep, reason).await,
            None => SessionRepository::end_all_for_user_on_tx(&mut tx, user_id, reason).await,
        }
        .map_err(AuthError::Internal)?;

        sqlx::query(
            "UPDATE sapiens.device_trust_keys SET revoked_at = NOW() \
             WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.into()))?;

        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.into()))?;

        self.email.send_password_changed_email(user_email).await;

        Ok(())
    }

    // ── Get Profile ─────────────────────────────────────────────────────────

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfile, AuthError> {
        let user = self
            .user_repo
            .find_by_id(&user_id.to_string())
            .await
            .map_err(|e| AuthError::Internal(e))?
            .ok_or_else(|| AuthError::NotFound("User not found".into()))?;

        let roles = self.user_repo.lookup_user_roles(user.id).await;
        let raw_meta = self
            .user_repo
            .get_user_metadata_raw(user.id)
            .await
            .map_err(|e| AuthError::Internal(e))?;
        Ok(user_to_profile(&user, roles, &raw_meta))
    }

    // ── Update Profile ──────────────────────────────────────────────────────

    pub async fn update_profile(
        &self,
        user_id: Uuid,
        username: Option<String>,
        full_name: Option<String>,
    ) -> Result<UserProfile, AuthError> {
        // Update username
        if let Some(ref uname) = username {
            self.user_repo
                .update_username(user_id, uname)
                .await
                .map_err(|e| {
                    let msg = e.to_string();
                    if msg.contains("unique") || msg.contains("duplicate") || msg.contains("constraint") {
                        AuthError::Conflict("Username already taken".into())
                    } else {
                        AuthError::Internal(e)
                    }
                })?;
        }

        // Update full_name in metadata
        if let Some(ref name) = full_name {
            let parts: Vec<&str> = name.splitn(2, ' ').collect();
            let first = parts.first().unwrap_or(&"");
            let last = parts.get(1).unwrap_or(&"");
            let patch = serde_json::json!({
                "first_name": first,
                "last_name": last,
                "updated_at": Utc::now().to_rfc3339()
            });
            self.user_repo
                .merge_metadata(user_id, &patch)
                .await
                .map_err(|e| AuthError::Internal(e))?;
        }

        // Re-fetch with raw metadata
        let user = self
            .user_repo
            .find_by_id(&user_id.to_string())
            .await
            .map_err(|e| AuthError::Internal(e))?
            .ok_or_else(|| AuthError::NotFound("User not found".into()))?;
        let roles = self.user_repo.lookup_user_roles(user.id).await;
        let raw_meta = self
            .user_repo
            .get_user_metadata_raw(user.id)
            .await
            .map_err(|e| AuthError::Internal(e))?;
        Ok(user_to_profile(&user, roles, &raw_meta))
    }
}

/// Do `work` without making the caller wait for it, with the log fields of the request.
fn after_the_answer(work: impl std::future::Future<Output = ()> + Send + 'static) {
    tokio::spawn(work.in_current_span());
}

/// Store a new password-reset code for `user` and mail it to `to`. A code that could not be stored
/// can never be redeemed, so it is not mailed.
async fn mail_new_reset_code(
    tokens: &PasswordResetTokenRepository,
    mailer: &AuthEmailService,
    user: Uuid,
    to: &str,
) {
    let otp = crypto::generate_otp();
    let expires = Utc::now() + Duration::minutes(15);
    match tokens
        .create_reset_token(user, &crypto::hash_token(&otp), expires, &now_metadata())
        .await
    {
        Ok(_) => mailer.send_password_reset_email(to, &otp).await,
        Err(e) => error!(
            "Failed to store password reset token for user {}: {}; no reset mail sent",
            user, e
        ),
    }
}

/// Replace the pending verification codes of `user` with a new one and mail it to `to`, unless the
/// last one is less than two minutes old. A code that could not be stored is not mailed.
async fn mail_new_verification_code(
    tokens: &EmailVerificationTokenRepository,
    mailer: &AuthEmailService,
    user: Uuid,
    to: &str,
) {
    let lifetime = Duration::minutes(30);
    if let Ok(Some(expires_at)) = tokens.latest_pending_expires_at(user).await {
        if Utc::now() - (expires_at - lifetime) < Duration::minutes(2) {
            return;
        }
    }
    if let Err(e) = tokens.revoke_pending_for_user(user).await {
        warn!("Failed to revoke pending tokens for user {}: {}", user, e);
    }
    let otp = crypto::generate_otp();
    match tokens
        .create_verification_token(
            user,
            &crypto::hash_token(&otp),
            to,
            Utc::now() + lifetime,
            &now_metadata(),
        )
        .await
    {
        Ok(_) => mailer.send_verification_email(to, &otp).await,
        Err(e) => error!(
            "Failed to store verification token for user {}: {}; no mail sent",
            user, e
        ),
    }
}

// ── Private Helpers ───────────────────────────────────────────────────────────

/// Create a user under a username derived from their address. Each try runs in
/// a savepoint, so a taken username leaves the transaction usable for the next.
async fn create_user_with_derived_username(
    tx: &mut sqlx::PgConnection,
    email: &str,
    password_hash: &str,
    metadata: &serde_json::Value,
) -> Result<Uuid, AuthError> {
    let name = username_from_email(email);
    let mut username = match &name {
        Some(name) if USERNAME_LENGTH.contains(&name.len()) => name.clone(),
        short => with_random_suffix(short.as_deref()),
    };
    for _ in 1..USERNAME_ATTEMPTS {
        let mut savepoint = tx.begin().await.map_err(|e| AuthError::Internal(e.into()))?;
        match create_user_in_transaction(&mut savepoint, &username, email, password_hash, metadata).await {
            Err(AuthError::Conflict(reason)) if reason == USERNAME_TAKEN => {
                savepoint.rollback().await.map_err(|e| AuthError::Internal(e.into()))?;
                username = with_random_suffix(name.as_deref());
            }
            Ok(user_id) => {
                savepoint.commit().await.map_err(|e| AuthError::Internal(e.into()))?;
                return Ok(user_id);
            }
            Err(e) => return Err(e),
        }
    }
    create_user_in_transaction(tx, &username, email, password_hash, metadata).await
}

/// Create user within a transaction for atomicity with verification token.
/// This private helper encapsulates the user creation SQL while allowing
/// the caller to manage the transaction lifecycle.
async fn create_user_in_transaction(
    tx: &mut sqlx::PgConnection,
    username: &str,
    email: &str,
    password_hash: &str,
    metadata: &serde_json::Value,
) -> Result<Uuid, AuthError> {
    let query = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (username, email, password_hash, status, email_verified, metadata) \
         VALUES ($1, $2, $3, 'pending_verification', false, $4) \
         RETURNING id",
    )
    .bind(username)
    .bind(email)
    .bind(password_hash)
    .bind(metadata);

    query.fetch_one(&mut *tx).await.map_err(|e| {
        let taken = e
            .as_database_error()
            .filter(|db_err| db_err.is_unique_violation())
            .and_then(|db_err| db_err.constraint());
        match taken {
            Some(constraint) if constraint.contains("username") => {
                AuthError::Conflict(USERNAME_TAKEN.into())
            }
            Some(constraint) if constraint.contains("email") => {
                AuthError::Conflict("Email already registered".into())
            }
            _ => {
                error!("Registration DB error: {}", e);
                AuthError::Internal(anyhow::anyhow!("Failed to create user: {e}"))
            }
        }
    })
}
