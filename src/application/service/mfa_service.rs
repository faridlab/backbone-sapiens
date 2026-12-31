//! Two-factor sign-in: enrolment of an authenticator app, code checks, backup
//! codes, and the challenge that holds a sign-in until its second step.
//!
//! The enrolment is a plain request and answer, so it is service code, not a
//! workflow: the person scans a secret, types the code their app shows, and
//! gets their backup codes in the same answer. (The `MFASetup` engine workflow
//! this replaces waited for an event nothing raised, and emitted the backup
//! codes in plain text on the outbox.)
//!
//! Every rule here has a stable error code ([`MfaError::code`]) and is declared
//! in `schema/hooks/mfa_device.hook.yaml`.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use uuid::Uuid;

use crate::application::service::credential_crypto::{self, CredentialScope, CryptoError};
use crate::domain::mfa::totp::{self, TotpCode, TotpRejection, TotpSeed};
use crate::domain::mfa::BackupCode;
use crate::infrastructure::auth::crypto;
pub use crate::infrastructure::persistence::mfa_repository::ClientInfo;
use crate::infrastructure::persistence::mfa_repository::{
    ActivationOutcome, AttemptClaim, EnrolRefusal, MfaRepository, NewChallenge, TotpDeviceRow,
};

/// Seconds a sign-in challenge lives.
pub const SIGN_IN_CHALLENGE_TTL_SECONDS: i32 = 300;
/// Seconds an enrolment challenge lives: long enough to install an app.
pub const ENROLMENT_CHALLENGE_TTL_SECONDS: i32 = 600;
/// Codes a challenge accepts before it is spent.
pub const CHALLENGE_MAX_ATTEMPTS: i32 = 5;
/// The name an authenticator gets when the person gives none.
pub const DEFAULT_DEVICE_NAME: &str = "Authenticator app";
/// The issuer authenticator apps show when the host names none.
pub const DEFAULT_ISSUER: &str = "Sapiens";

/// The scope a TOTP seed is sealed under: bound to its user, so a sealed seed
/// copied onto another user's row fails authentication when opened.
const SEED_PROVIDER: &str = "sapiens-mfa";
const SEED_PURPOSE: &str = "totp_seed";
const DEVICE_NAME_MAX: usize = 100;

/// Why a two-factor request is refused.
#[derive(Debug, thiserror::Error)]
pub enum MfaError {
    /// The code is not six digits.
    #[error("a code is six digits")]
    CodeMalformed,
    /// The code is not the authenticator's code for now.
    #[error("the code is not valid")]
    CodeInvalid,
    /// The code was already used.
    #[error("the code was already used; wait for the next one")]
    CodeReplayed,
    /// Too many refused codes: the authenticator is locked for a while.
    #[error("too many refused codes; try again later or use a backup code")]
    DeviceLocked,
    /// The backup code is malformed, unknown, used or retired.
    #[error("the backup code is not valid")]
    BackupCodeInvalid,
    /// The user has no confirmed authenticator.
    #[error("two-factor sign-in is not set up")]
    NotEnrolled,
    /// The user already has a confirmed authenticator.
    #[error("two-factor sign-in is already set up; turn it off first")]
    AlreadyEnrolled,
    /// There is no enrolment waiting for its first code.
    #[error("no enrolment is waiting to be confirmed; start again")]
    NoPendingEnrolment,
    /// The user holds the most devices allowed.
    #[error("too many devices")]
    TooManyDevices,
    /// Another of the user's devices has this name.
    #[error("a device of this name exists")]
    DuplicateDeviceName,
    /// The sign-in challenge is unknown, expired, used or out of attempts.
    #[error("the sign-in step expired; sign in again")]
    ChallengeInvalid,
    /// No live user has this id.
    #[error("user not found")]
    UserNotFound,
    /// `CREDENTIAL_MASTER_KEY` is missing, or a stored seed does not open
    /// (also checked before an enrolment starts): two-factor fails closed.
    #[error("the two-factor secret store is unavailable")]
    SecretStoreUnavailable,
    /// The database failed.
    #[error("two-factor storage failed: {0}")]
    Database(#[from] sqlx::Error),
    /// Something that should not fail did (a hashing task died).
    #[error("two-factor failed: {0}")]
    Internal(String),
}

impl MfaError {
    /// The stable code of the refusal, as declared in the hook spec.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::CodeMalformed => "MFA_CODE_MALFORMED",
            Self::CodeInvalid => "MFA_CODE_INVALID",
            Self::CodeReplayed => "MFA_CODE_REPLAYED",
            Self::DeviceLocked => "MFA_DEVICE_LOCKED",
            Self::BackupCodeInvalid => "MFA_BACKUP_CODE_INVALID",
            Self::NotEnrolled => "MFA_NOT_ENROLLED",
            Self::AlreadyEnrolled => "MULTIPLE_TOTP_DEVICES",
            Self::NoPendingEnrolment => "MFA_NO_PENDING_ENROLMENT",
            Self::TooManyDevices => "MAX_DEVICES_EXCEEDED",
            Self::DuplicateDeviceName => "DUPLICATE_DEVICE_NAME",
            Self::ChallengeInvalid => "MFA_CHALLENGE_INVALID",
            Self::UserNotFound => "MFA_USER_NOT_FOUND",
            Self::SecretStoreUnavailable => "MFA_SECRET_STORE_UNAVAILABLE",
            Self::Database(_) | Self::Internal(_) => "MFA_INTERNAL",
        }
    }
}

/// What proves the second factor.
#[derive(Clone)]
pub enum MfaProof {
    /// A code from the authenticator app.
    Code(String),
    /// One of the backup codes.
    BackupCode(String),
}

/// Without the code, so that a debug log does not hold it.
impl std::fmt::Debug for MfaProof {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Code(_) => "Code(..)",
            Self::BackupCode(_) => "BackupCode(..)",
        })
    }
}

/// An enrolment waiting for its first code.
#[derive(Clone)]
pub struct EnrolmentStart {
    /// The pending device.
    pub device_id: Uuid,
    /// The seed as base32, for typing into an app by hand.
    pub secret: String,
    /// The `otpauth://` URL, for a QR code.
    pub otpauth_url: String,
}

/// Without the seed, so that a debug log does not hold it.
impl std::fmt::Debug for EnrolmentStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnrolmentStart")
            .field("device_id", &self.device_id)
            .finish_non_exhaustive()
    }
}

/// A user's two-factor state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MfaStatus {
    /// A confirmed authenticator exists.
    pub enrolled: bool,
    /// An enrolment waits for its first code.
    pub enrolment_pending: bool,
    /// Backup codes still usable.
    pub backup_codes_remaining: i64,
}

/// A challenge handed to the client: the token to present at the next step.
#[derive(Clone)]
pub struct IssuedChallenge {
    /// The secret token; only its hash is stored.
    pub token: String,
    /// Seconds until it expires.
    pub expires_in: i32,
}

/// Without the token, so that a debug log does not hold it.
impl std::fmt::Debug for IssuedChallenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssuedChallenge")
            .field("expires_in", &self.expires_in)
            .finish_non_exhaustive()
    }
}

/// A completed challenge: whose sign-in it was, and its remember-me choice.
#[derive(Debug, Clone, Copy)]
pub struct CompletedChallenge {
    /// The user signing in.
    pub user_id: Uuid,
    /// Their keep-me-signed-in choice.
    pub remember_me: bool,
}

/// A challenge whose second step is proven and which is still open.
#[derive(Debug, Clone)]
pub(crate) struct ProvenChallenge {
    id: Uuid,
    /// Whose sign-in it is.
    pub(crate) user_id: Uuid,
    /// The persistence choice of the password step.
    pub(crate) remember_me: bool,
    method: &'static str,
    enrolment: Option<ProvenEnrolment>,
}

/// An authenticator whose first code was right and which is not confirmed yet.
#[derive(Debug, Clone)]
struct ProvenEnrolment {
    device: Uuid,
    step: i64,
    code_hashes: Vec<String>,
    client: ClientInfo,
}

fn activated(outcome: ActivationOutcome) -> Result<(), MfaError> {
    match outcome {
        ActivationOutcome::Activated => Ok(()),
        ActivationOutcome::Replayed => Err(MfaError::CodeReplayed),
        ActivationOutcome::NotPending => Err(MfaError::NoPendingEnrolment),
    }
}

/// What a sign-in is held for after its password step.
#[derive(Debug, Clone, Copy)]
pub(crate) enum HeldFor {
    /// A code of this confirmed authenticator, or a backup code.
    SecondFactor { device: Uuid },
    /// Setting an authenticator up.
    Enrolment,
}

/// The two-factor service. Cheap to share behind an `Arc`.
pub struct MfaService {
    repo: MfaRepository,
    issuer: String,
}

impl MfaService {
    /// A service over `pool`, naming itself [`DEFAULT_ISSUER`] to apps.
    #[must_use]
    pub fn new(pool: sqlx::PgPool) -> Self {
        Self {
            repo: MfaRepository::new(pool),
            issuer: DEFAULT_ISSUER.to_string(),
        }
    }

    /// Name the issuer authenticator apps show beside the account (the
    /// product's name).
    #[must_use]
    pub fn with_issuer(mut self, issuer: impl Into<String>) -> Self {
        self.issuer = issuer.into();
        self
    }

    // ── Enrolment ───────────────────────────────────────────────────────────

    /// Start (or restart) enrolment: mint a seed, store it sealed on a pending
    /// device, and answer the secret and `otpauth://` URL to show once.
    ///
    /// # Errors
    /// [`MfaError::AlreadyEnrolled`], [`MfaError::TooManyDevices`],
    /// [`MfaError::DuplicateDeviceName`], [`MfaError::UserNotFound`],
    /// [`MfaError::SecretStoreUnavailable`], or a storage failure.
    pub async fn start_enrolment(
        &self,
        user_id: Uuid,
        device_name: Option<&str>,
        client: &ClientInfo,
    ) -> Result<EnrolmentStart, MfaError> {
        let email = self
            .repo
            .user_email(user_id)
            .await?
            .ok_or(MfaError::UserNotFound)?;
        if self.repo.is_enrolled(user_id).await? {
            return Err(MfaError::AlreadyEnrolled);
        }
        let name: Option<String> = device_name
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|n| n.chars().take(DEVICE_NAME_MAX).collect());
        let master_key = master_key()?;
        self.ensure_key_opens_stored_seeds(&master_key).await?;
        let seed = TotpSeed::generate(&mut rand::thread_rng());
        let sealed = seal_seed(&master_key, user_id, &seed)?;
        let device_id = self
            .repo
            .replace_pending_totp_device(
                user_id,
                name.as_deref(),
                DEFAULT_DEVICE_NAME,
                &sealed,
                client,
            )
            .await?
            .map_err(|refusal| match refusal {
                EnrolRefusal::UserNotFound => MfaError::UserNotFound,
                EnrolRefusal::AlreadyEnrolled => MfaError::AlreadyEnrolled,
                EnrolRefusal::TooManyDevices => MfaError::TooManyDevices,
                EnrolRefusal::DuplicateName => MfaError::DuplicateDeviceName,
            })?;
        Ok(EnrolmentStart {
            device_id,
            secret: seed.to_base32(),
            otpauth_url: totp::otpauth_url(&seed, &self.issuer, &email),
        })
    }

    /// Confirm the pending enrolment with the first code the app shows: the
    /// device becomes the user's authenticator, two-factor turns on, and the
    /// ten backup codes are answered — this once; only their hashes are kept.
    ///
    /// # Errors
    /// [`MfaError::CodeMalformed`], [`MfaError::NoPendingEnrolment`],
    /// [`MfaError::DeviceLocked`], [`MfaError::CodeInvalid`],
    /// [`MfaError::CodeReplayed`], [`MfaError::SecretStoreUnavailable`], or a
    /// storage failure.
    pub async fn confirm_enrolment(
        &self,
        user_id: Uuid,
        code: &str,
        client: &ClientInfo,
    ) -> Result<Vec<BackupCode>, MfaError> {
        let (enrolment, codes) = self.check_pending_device(user_id, code, client).await?;
        let outcome = self
            .repo
            .activate_with_backup_codes(
                user_id,
                enrolment.device,
                enrolment.step,
                &enrolment.code_hashes,
                client,
            )
            .await?;
        activated(outcome)?;
        Ok(codes)
    }

    /// Check the first code of the pending authenticator and draw its backup
    /// codes. Nothing counts yet.
    async fn check_pending_device(
        &self,
        user_id: Uuid,
        code: &str,
        client: &ClientInfo,
    ) -> Result<(ProvenEnrolment, Vec<BackupCode>), MfaError> {
        let code = TotpCode::parse(code).map_err(|_| MfaError::CodeMalformed)?;
        let device = self
            .repo
            .pending_totp_device(user_id)
            .await?
            .ok_or(MfaError::NoPendingEnrolment)?;
        let step = self.check_code_against(user_id, &device, code).await?;
        let codes = BackupCode::generate_batch(&mut rand::thread_rng());
        let code_hashes = hash_backup_codes(&codes).await?;
        let enrolment = ProvenEnrolment {
            device: device.id,
            step,
            code_hashes,
            client: client.clone(),
        };
        Ok((enrolment, codes))
    }

    // ── Checks ──────────────────────────────────────────────────────────────

    /// Check a code from the user's authenticator, and burn it: the same code
    /// is refused afterwards.
    ///
    /// # Errors
    /// [`MfaError::CodeMalformed`], [`MfaError::NotEnrolled`],
    /// [`MfaError::DeviceLocked`], [`MfaError::CodeInvalid`],
    /// [`MfaError::CodeReplayed`], [`MfaError::SecretStoreUnavailable`], or a
    /// storage failure.
    pub async fn verify_code(&self, user_id: Uuid, code: &str) -> Result<(), MfaError> {
        let code = TotpCode::parse(code).map_err(|_| MfaError::CodeMalformed)?;
        let device = self
            .repo
            .active_totp_device(user_id)
            .await?
            .ok_or(MfaError::NotEnrolled)?;
        self.accept_code(user_id, &device, code).await
    }

    /// Use one backup code. Answers how many remain.
    ///
    /// # Errors
    /// [`MfaError::BackupCodeInvalid`] (malformed, unknown, used or retired),
    /// or a storage failure.
    pub async fn consume_backup_code(
        &self,
        user_id: Uuid,
        backup_code: &str,
        client: &ClientInfo,
    ) -> Result<i64, MfaError> {
        let code = BackupCode::parse(backup_code).map_err(|_| MfaError::BackupCodeInvalid)?;
        let candidates = self.repo.usable_backup_codes(user_id).await?;
        let matched = tokio::task::spawn_blocking(move || {
            candidates.into_iter().find_map(|(id, hash)| match crypto::verify_password(code.as_str(), &hash) {
                Ok(true) => Some(id),
                Ok(false) => None,
                Err(e) => {
                    // A stored hash that does not parse can never match; it is
                    // reported, and the search goes on through the others.
                    tracing::warn!(backup_code_id = %id, error = %e, "a stored backup code hash does not parse");
                    None
                }
            })
        })
        .await
        .map_err(|e| MfaError::Internal(format!("backup code check: {e}")))?;
        let id = matched.ok_or(MfaError::BackupCodeInvalid)?;
        if !self.repo.consume_backup_code(id, client).await? {
            return Err(MfaError::BackupCodeInvalid);
        }
        Ok(self.repo.remaining_backup_codes(user_id).await?)
    }

    /// Replace the user's backup codes with a new batch, on a current code.
    /// The old codes stop working; the new ones are answered this once.
    ///
    /// # Errors
    /// As [`verify_code`](Self::verify_code), or a storage failure.
    pub async fn regenerate_backup_codes(
        &self,
        user_id: Uuid,
        code: &str,
        client: &ClientInfo,
    ) -> Result<Vec<BackupCode>, MfaError> {
        let code = TotpCode::parse(code).map_err(|_| MfaError::CodeMalformed)?;
        let device = self
            .repo
            .active_totp_device(user_id)
            .await?
            .ok_or(MfaError::NotEnrolled)?;
        self.accept_code(user_id, &device, code).await?;
        let codes = BackupCode::generate_batch(&mut rand::thread_rng());
        let hashes = hash_backup_codes(&codes).await?;
        self.repo
            .replace_backup_codes(user_id, device.id, &hashes, client)
            .await?;
        Ok(codes)
    }

    /// Turn two-factor off, on a current code or a backup code: the
    /// authenticator is retired, the backup codes revoked, open challenges ended.
    ///
    /// # Errors
    /// [`MfaError::NotEnrolled`], the refusals of the proof, or a storage failure.
    pub async fn disable(
        &self,
        user_id: Uuid,
        proof: &MfaProof,
        client: &ClientInfo,
    ) -> Result<(), MfaError> {
        if !self.repo.is_enrolled(user_id).await? {
            return Err(MfaError::NotEnrolled);
        }
        self.prove(user_id, proof, client).await?;
        self.repo.disable(user_id).await?;
        Ok(())
    }

    /// Whether the user has a confirmed authenticator.
    ///
    /// # Errors
    /// A storage failure.
    pub async fn is_enrolled(&self, user_id: Uuid) -> Result<bool, MfaError> {
        Ok(self.repo.is_enrolled(user_id).await?)
    }

    /// The user's two-factor state.
    ///
    /// # Errors
    /// A storage failure.
    pub async fn status(&self, user_id: Uuid) -> Result<MfaStatus, MfaError> {
        Ok(MfaStatus {
            enrolled: self.repo.is_enrolled(user_id).await?,
            enrolment_pending: self.repo.pending_totp_device(user_id).await?.is_some(),
            backup_codes_remaining: self.repo.remaining_backup_codes(user_id).await?,
        })
    }

    // ── Sign-in challenges ──────────────────────────────────────────────────

    /// Hold a sign-in for its second step: a single-use token, alive
    /// [`SIGN_IN_CHALLENGE_TTL_SECONDS`], good for [`CHALLENGE_MAX_ATTEMPTS`] codes.
    ///
    /// # Errors
    /// [`MfaError::NotEnrolled`] or a storage failure.
    pub async fn open_sign_in_challenge(
        &self,
        user_id: Uuid,
        remember_me: bool,
        client: &ClientInfo,
    ) -> Result<IssuedChallenge, MfaError> {
        let held = self.second_factor(user_id).await?;
        let mut conn = self.repo.pool().acquire().await?;
        Self::open_challenge_on(&mut conn, user_id, held, remember_me, client).await
    }

    /// What a sign-in of an enrolled user waits for.
    pub(crate) async fn second_factor(&self, user_id: Uuid) -> Result<HeldFor, MfaError> {
        let device = self.repo.active_totp_device(user_id).await?;
        device
            .map(|device| HeldFor::SecondFactor { device: device.id })
            .ok_or(MfaError::NotEnrolled)
    }

    /// Hold a sign-in until the user enrols, as the host's policy requires.
    ///
    /// # Errors
    /// A storage failure.
    pub async fn open_enrolment_challenge(
        &self,
        user_id: Uuid,
        remember_me: bool,
        client: &ClientInfo,
    ) -> Result<IssuedChallenge, MfaError> {
        let mut conn = self.repo.pool().acquire().await?;
        Self::open_challenge_on(&mut conn, user_id, HeldFor::Enrolment, remember_me, client).await
    }

    /// Complete a sign-in challenge with a code or a backup code. Each try
    /// counts against the challenge; a spent, expired or used challenge
    /// answers [`MfaError::ChallengeInvalid`].
    ///
    /// # Errors
    /// [`MfaError::ChallengeInvalid`], the refusals of the proof, or a storage failure.
    pub async fn redeem_sign_in_challenge(
        &self,
        token: &str,
        proof: &MfaProof,
        client: &ClientInfo,
    ) -> Result<CompletedChallenge, MfaError> {
        let proven = self.prove_sign_in_challenge(token, proof, client).await?;
        self.complete(proven).await
    }

    /// The proof of [`Self::redeem_sign_in_challenge`] alone. The challenge
    /// stays open for [`Self::complete_on_tx`], which closes it together with
    /// opening the session.
    pub(crate) async fn prove_sign_in_challenge(
        &self,
        token: &str,
        proof: &MfaProof,
        client: &ClientInfo,
    ) -> Result<ProvenChallenge, MfaError> {
        let row = self
            .repo
            .claim_challenge_attempt(&crypto::hash_token(token), "sign_in")
            .await?
            .ok_or(MfaError::ChallengeInvalid)?;
        if let Err(refused) = self.prove(row.user_id, proof, client).await {
            self.repo.fail_challenge_if_spent(row.id).await?;
            return Err(refused);
        }
        let method = match proof {
            MfaProof::Code(_) => "totp",
            MfaProof::BackupCode(_) => "backup_code",
        };
        Ok(ProvenChallenge {
            id: row.id,
            user_id: row.user_id,
            remember_me: row.remember_me,
            method,
            enrolment: None,
        })
    }

    /// Close a proven challenge on the caller's transaction, which holds the
    /// account lock and opens the session, and confirm the authenticator it
    /// enrolled. An ending that came first closed the challenge, and then none
    /// of the three happens.
    pub(crate) async fn complete_on_tx(
        conn: &mut sqlx::PgConnection,
        proven: &ProvenChallenge,
    ) -> Result<(), MfaError> {
        if !MfaRepository::complete_challenge_on(&mut *conn, proven.id, proven.method).await? {
            return Err(MfaError::ChallengeInvalid);
        }
        let Some(enrolment) = &proven.enrolment else {
            return Ok(());
        };
        let outcome = MfaRepository::activate_on(
            conn,
            proven.user_id,
            enrolment.device,
            enrolment.step,
            &enrolment.code_hashes,
            &enrolment.client,
        )
        .await?;
        activated(outcome)
    }

    async fn complete(&self, proven: ProvenChallenge) -> Result<CompletedChallenge, MfaError> {
        let mut tx = self.repo.pool().begin().await?;
        if !MfaRepository::lock_account(&mut tx, proven.user_id).await? {
            return Err(MfaError::UserNotFound);
        }
        Self::complete_on_tx(&mut tx, &proven).await?;
        tx.commit().await?;
        Ok(CompletedChallenge {
            user_id: proven.user_id,
            remember_me: proven.remember_me,
        })
    }

    /// Start enrolment under an enrolment challenge (the user has no tokens yet).
    ///
    /// # Errors
    /// [`MfaError::ChallengeInvalid`] or the refusals of [`start_enrolment`](Self::start_enrolment).
    pub async fn start_challenged_enrolment(
        &self,
        token: &str,
        client: &ClientInfo,
    ) -> Result<EnrolmentStart, MfaError> {
        let row = self
            .repo
            .live_challenge(&crypto::hash_token(token), "enrolment")
            .await?
            .ok_or(MfaError::ChallengeInvalid)?;
        self.start_enrolment(row.user_id, None, client).await
    }

    /// Confirm enrolment under an enrolment challenge, completing the sign-in.
    /// Answers whose sign-in it was and the backup codes (this once).
    ///
    /// # Errors
    /// [`MfaError::ChallengeInvalid`] or the refusals of [`confirm_enrolment`](Self::confirm_enrolment).
    pub async fn confirm_challenged_enrolment(
        &self,
        token: &str,
        code: &str,
        client: &ClientInfo,
    ) -> Result<(CompletedChallenge, Vec<BackupCode>), MfaError> {
        let (proven, codes) = self.prove_enrolment_challenge(token, code, client).await?;
        Ok((self.complete(proven).await?, codes))
    }

    /// The code check of [`Self::confirm_challenged_enrolment`] alone; the
    /// challenge stays open, and the authenticator pending, for
    /// [`Self::complete_on_tx`].
    pub(crate) async fn prove_enrolment_challenge(
        &self,
        token: &str,
        code: &str,
        client: &ClientInfo,
    ) -> Result<(ProvenChallenge, Vec<BackupCode>), MfaError> {
        let row = self
            .repo
            .claim_challenge_attempt(&crypto::hash_token(token), "enrolment")
            .await?
            .ok_or(MfaError::ChallengeInvalid)?;
        let (enrolment, codes) = match self.check_pending_device(row.user_id, code, client).await {
            Ok(checked) => checked,
            Err(refused) => {
                self.repo.fail_challenge_if_spent(row.id).await?;
                return Err(refused);
            }
        };
        Ok((
            ProvenChallenge {
                id: row.id,
                user_id: row.user_id,
                remember_me: row.remember_me,
                method: "totp",
                enrolment: Some(enrolment),
            },
            codes,
        ))
    }

    // ── Internals ───────────────────────────────────────────────────────────

    /// Refuse when the key the service runs with does not open the newest
    /// confirmed seed: the key was replaced, and a seed sealed now would stop
    /// opening once the right key is back, locking its owner out. The check
    /// opens a real stored seed rather than a separate check value, so it
    /// cannot drift from what sign-in needs, and it costs one small read and
    /// one AES-GCM open. With no confirmed seed stored there is nothing to
    /// compare against, and enrolment goes on.
    async fn ensure_key_opens_stored_seeds(&self, master_key: &[u8]) -> Result<(), MfaError> {
        let Some((owner, sealed)) = self.repo.newest_confirmed_sealed_seed().await? else {
            return Ok(());
        };
        open_seed(master_key, owner, &sealed)
            .inspect_err(|_| {
                tracing::error!(
                    "CREDENTIAL_MASTER_KEY does not open the stored two-factor seeds; \
                     enrolment is refused until the key that sealed them is restored"
                );
            })
            .map(|_| ())
    }

    /// Open a challenge on the caller's connection. A caller that has checked a
    /// password holds the account lock and has checked it again under the lock.
    pub(crate) async fn open_challenge_on(
        conn: &mut sqlx::PgConnection,
        user_id: Uuid,
        held: HeldFor,
        remember_me: bool,
        client: &ClientInfo,
    ) -> Result<IssuedChallenge, MfaError> {
        let (device_id, purpose, ttl_seconds) = match held {
            HeldFor::SecondFactor { device } => {
                (Some(device), "sign_in", SIGN_IN_CHALLENGE_TTL_SECONDS)
            }
            HeldFor::Enrolment => (None, "enrolment", ENROLMENT_CHALLENGE_TTL_SECONDS),
        };
        let mut secret = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut secret);
        let token = URL_SAFE_NO_PAD.encode(secret);
        let handle = Uuid::new_v4().to_string();
        let token_hash = crypto::hash_token(&token);
        MfaRepository::open_challenge_on(
            conn,
            &NewChallenge {
                user_id,
                device_id,
                purpose,
                remember_me,
                handle: &handle,
                token_hash: &token_hash,
                ttl_seconds,
                max_attempts: CHALLENGE_MAX_ATTEMPTS,
                client,
            },
        )
        .await?;
        Ok(IssuedChallenge {
            token,
            expires_in: ttl_seconds,
        })
    }

    async fn prove(
        &self,
        user_id: Uuid,
        proof: &MfaProof,
        client: &ClientInfo,
    ) -> Result<(), MfaError> {
        match proof {
            MfaProof::Code(code) => self.verify_code(user_id, code).await,
            MfaProof::BackupCode(code) => self
                .consume_backup_code(user_id, code, client)
                .await
                .map(|_| ()),
        }
    }

    /// Check `code` on a confirmed device and burn its step.
    async fn accept_code(
        &self,
        user_id: Uuid,
        device: &TotpDeviceRow,
        code: TotpCode,
    ) -> Result<(), MfaError> {
        let step = self.check_code_against(user_id, device, code).await?;
        if self.repo.accept_code(device.id, step).await? {
            Ok(())
        } else {
            // Another request burned this step first.
            self.repo.record_code_failure(device.id).await?;
            Err(MfaError::CodeReplayed)
        }
    }

    /// Count the attempt, then check `code` against the device's seed and its
    /// last used step. Answers the code's step; a refusal is recorded against
    /// the device and locks it after too many.
    async fn check_code_against(
        &self,
        user_id: Uuid,
        device: &TotpDeviceRow,
        code: TotpCode,
    ) -> Result<i64, MfaError> {
        if self.repo.claim_code_attempt(device.id).await? == AttemptClaim::Locked {
            return Err(MfaError::DeviceLocked);
        }
        let sealed = device
            .sealed_seed
            .as_deref()
            .ok_or(MfaError::SecretStoreUnavailable)?;
        let seed = open_seed(&master_key()?, user_id, sealed)?;
        let now = u64::try_from(chrono::Utc::now().timestamp())
            .map_err(|_| MfaError::Internal("the clock is before 1970".into()))?;
        let last_used = device.last_used_step.and_then(|s| u64::try_from(s).ok());
        match totp::verify(&seed, code, now, last_used) {
            Ok(step) => {
                i64::try_from(step).map_err(|_| MfaError::Internal("time step out of range".into()))
            }
            Err(rejection) => {
                self.repo.record_code_failure(device.id).await?;
                Err(match rejection {
                    TotpRejection::Mismatch => MfaError::CodeInvalid,
                    TotpRejection::Replayed => MfaError::CodeReplayed,
                })
            }
        }
    }
}

fn master_key() -> Result<Vec<u8>, MfaError> {
    credential_crypto::master_key_from_env().map_err(|_| MfaError::SecretStoreUnavailable)
}

fn seed_scope(user_id: Uuid) -> CredentialScope {
    CredentialScope {
        provider: SEED_PROVIDER.to_string(),
        account_ref: user_id.to_string(),
        purpose: SEED_PURPOSE.to_string(),
    }
}

/// Seal a seed for its user, as `<key id>:<base64 envelope>`.
fn seal_seed(master_key: &[u8], user_id: Uuid, seed: &TotpSeed) -> Result<String, MfaError> {
    let envelope = credential_crypto::seal(master_key, &seed_scope(user_id), seed.expose())
        .map_err(|_: CryptoError| MfaError::SecretStoreUnavailable)?;
    Ok(format!("{}:{envelope}", credential_crypto::CURRENT_KEY_ID))
}

/// Open a sealed seed of its user.
fn open_seed(master_key: &[u8], user_id: Uuid, stored: &str) -> Result<TotpSeed, MfaError> {
    let (key_id, envelope) = stored
        .split_once(':')
        .ok_or(MfaError::SecretStoreUnavailable)?;
    let opened = credential_crypto::open(master_key, key_id, &seed_scope(user_id), envelope)
        .map_err(|_| MfaError::SecretStoreUnavailable)?;
    TotpSeed::from_bytes(opened.expose()).map_err(|_| MfaError::SecretStoreUnavailable)
}

/// Argon2id-hash a batch of backup codes off the async workers (each hash
/// costs tens of milliseconds by design).
async fn hash_backup_codes(codes: &[BackupCode]) -> Result<Vec<String>, MfaError> {
    let plain: Vec<BackupCode> = codes.to_vec();
    tokio::task::spawn_blocking(move || {
        plain
            .iter()
            .map(|code| {
                crypto::hash_password(code.as_str())
                    .map_err(|e| MfaError::Internal(format!("backup code hash: {e}")))
            })
            .collect::<Result<Vec<_>, _>>()
    })
    .await
    .map_err(|e| MfaError::Internal(format!("backup code hash: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_seed_opens_for_its_user_only() {
        let key = [9u8; 32];
        let user = Uuid::new_v4();
        let seed = TotpSeed::generate(&mut rand::thread_rng());
        let sealed = seal_seed(&key, user, &seed).expect("seal");
        assert!(
            sealed.starts_with("k1:"),
            "the key generation is stored with the envelope"
        );
        assert!(
            sealed.len() <= 255,
            "the sealed seed fits the secret column"
        );
        assert!(
            !sealed.contains(&seed.to_base32()),
            "the seed is not readable in the stored form"
        );
        let opened = open_seed(&key, user, &sealed).expect("open");
        assert_eq!(opened.expose(), seed.expose());
        assert!(matches!(
            open_seed(&key, Uuid::new_v4(), &sealed),
            Err(MfaError::SecretStoreUnavailable)
        ));
        assert!(matches!(
            open_seed(&[8u8; 32], user, &sealed),
            Err(MfaError::SecretStoreUnavailable)
        ));
        assert!(matches!(
            open_seed(&key, user, "no-separator"),
            Err(MfaError::SecretStoreUnavailable)
        ));
    }

    #[test]
    fn every_refusal_has_a_stable_code() {
        let all = [
            MfaError::CodeMalformed,
            MfaError::CodeInvalid,
            MfaError::CodeReplayed,
            MfaError::DeviceLocked,
            MfaError::BackupCodeInvalid,
            MfaError::NotEnrolled,
            MfaError::AlreadyEnrolled,
            MfaError::NoPendingEnrolment,
            MfaError::TooManyDevices,
            MfaError::DuplicateDeviceName,
            MfaError::ChallengeInvalid,
            MfaError::UserNotFound,
            MfaError::SecretStoreUnavailable,
        ];
        let mut codes: Vec<&str> = all.iter().map(MfaError::code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), all.len(), "codes are distinct");
    }
}
