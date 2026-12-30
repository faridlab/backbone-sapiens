//! The two-factor tables, written by hand: `mfa_devices` (the authenticator),
//! `mfa_backup_codes` (hashed one-time codes), `mfa_sessions` (the sign-in
//! challenges) and the `mfa_enabled` flag of `user_settings`.
//!
//! The generic services cannot say what two-factor needs: a code is accepted
//! by a compare-and-set on the device's last used step, a challenge attempt is
//! claimed by a conditional update, and enrolment writes the device, its
//! backup codes and the settings flag in one transaction. Every write that
//! changes a user's two-factor state first locks that user's row, so two
//! requests for one user run one after the other.
//!
//! The rules this file holds are declared in `schema/hooks/mfa_device.hook.yaml`
//! with `enforced_by:` pointing here.

use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

/// Failed code attempts in a row that lock a device.
pub const MAX_CODE_ATTEMPTS: i32 = 5;
/// Minutes a device stays locked after [`MAX_CODE_ATTEMPTS`] failures.
pub const LOCK_MINUTES: i32 = 15;
/// Devices a user may hold at once (active, not deleted).
pub const MAX_DEVICES: i64 = 10;
/// The version stamped on backup codes hashed with argon2id; rows of any other
/// version (the unsalted SHA-256 of earlier releases) never verify.
pub const BACKUP_CODE_ALGORITHM: &str = "argon2id-v1";
/// Backup codes do not lapse on their own: a regeneration or turning
/// two-factor off retires them. The column is required, so it is set far out.
const BACKUP_CODE_LIFETIME_DAYS: i32 = 3650;

/// Where a request came from, as stored beside what it wrote.
#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
    /// The client address (the proxy's `x-forwarded-for` first hop).
    pub ip: String,
    /// The client's user agent, when it sent one.
    pub user_agent: Option<String>,
}

impl ClientInfo {
    /// A client the caller knows nothing about.
    #[must_use]
    pub fn unknown() -> Self {
        Self {
            ip: "unknown".to_string(),
            user_agent: None,
        }
    }

    /// The address as the 45-character columns hold it (an IPv6 address with a
    /// zone fits; anything longer is not an address and is cut).
    fn ip_column(&self) -> String {
        let ip = self.ip.trim();
        let ip = if ip.is_empty() { "unknown" } else { ip };
        ip.chars().take(45).collect()
    }

    /// The user agent as the 500-character columns hold it.
    fn user_agent_column(&self) -> Option<String> {
        self.user_agent
            .as_ref()
            .map(|ua| ua.chars().take(500).collect())
    }
}

/// A user's TOTP device as the service needs it.
#[derive(Debug, Clone)]
pub struct TotpDeviceRow {
    /// The device id.
    pub id: Uuid,
    /// The sealed seed (`<key id>:<base64>`).
    pub sealed_seed: Option<String>,
    /// The last time step a code was accepted for.
    pub last_used_step: Option<i64>,
}

/// Why an enrolment could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnrolRefusal {
    /// No live user has this id.
    UserNotFound,
    /// The user already has a confirmed authenticator.
    AlreadyEnrolled,
    /// The user holds [`MAX_DEVICES`] devices already.
    TooManyDevices,
    /// Another of the user's devices has this name.
    DuplicateName,
}

/// What a confirmation found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationOutcome {
    /// The device is confirmed, its backup codes stored and two-factor is on.
    Activated,
    /// The code's step is not later than the last accepted one.
    Replayed,
    /// The device is no longer pending (confirmed or retired meanwhile).
    NotPending,
}

/// What a code attempt claim found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptClaim {
    /// The attempt is counted; this many attempts since the last success.
    Claimed(i32),
    /// The device is locked until its lock expires.
    Locked,
}

/// A challenge row, as a redemption needs it.
#[derive(Debug, Clone)]
pub struct ChallengeRow {
    /// The challenge id.
    pub id: Uuid,
    /// The user signing in.
    pub user_id: Uuid,
    /// The keep-me-signed-in choice of that sign-in.
    pub remember_me: bool,
}

/// What a new challenge is opened with.
#[derive(Debug, Clone)]
pub struct NewChallenge<'a> {
    /// The user signing in.
    pub user_id: Uuid,
    /// Their confirmed device, for a sign-in challenge; none for enrolment.
    pub device_id: Option<Uuid>,
    /// `sign_in` or `enrolment` (the `mfa_challenge_purpose` labels).
    pub purpose: &'a str,
    /// The sign-in's keep-me-signed-in choice.
    pub remember_me: bool,
    /// A public handle for the row (not a credential).
    pub handle: &'a str,
    /// SHA-256 hex of the secret token the client holds.
    pub token_hash: &'a str,
    /// Seconds the challenge lives.
    pub ttl_seconds: i32,
    /// Attempts it allows.
    pub max_attempts: i32,
    /// Where the sign-in came from.
    pub client: &'a ClientInfo,
}

/// The hand-written persistence of two-factor sign-in.
#[derive(Clone)]
pub struct MfaRepository {
    pool: PgPool,
}

impl MfaRepository {
    /// A repository over `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Lock the account row for the transaction; `false` when there is no live user.
    pub(crate) async fn lock_account(
        conn: &mut PgConnection,
        user_id: Uuid,
    ) -> Result<bool, sqlx::Error> {
        lock_user(conn, user_id).await
    }

    pub(crate) const fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The e-mail address of a live user, which names their authenticator entry.
    ///
    /// # Errors
    /// The database error.
    pub async fn user_email(&self, user_id: Uuid) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT email FROM users WHERE id = $1 AND (metadata->>'deleted_at') IS NULL",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// The user's confirmed TOTP device, if any.
    ///
    /// # Errors
    /// The database error.
    pub async fn active_totp_device(
        &self,
        user_id: Uuid,
    ) -> Result<Option<TotpDeviceRow>, sqlx::Error> {
        self.totp_device(user_id, true).await
    }

    /// The user's TOTP device awaiting its first code, if any.
    ///
    /// # Errors
    /// The database error.
    pub async fn pending_totp_device(
        &self,
        user_id: Uuid,
    ) -> Result<Option<TotpDeviceRow>, sqlx::Error> {
        self.totp_device(user_id, false).await
    }

    async fn totp_device(
        &self,
        user_id: Uuid,
        confirmed: bool,
    ) -> Result<Option<TotpDeviceRow>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT id, secret, totp_last_used_step FROM sapiens.mfa_devices \
             WHERE user_id = $1 AND device_type = 'totp' AND status = 'active' \
               AND (verified_at IS NOT NULL) = $2 AND (metadata->>'deleted_at') IS NULL \
             ORDER BY enrolled_at DESC LIMIT 1",
        )
        .bind(user_id)
        .bind(confirmed)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| {
            Ok(TotpDeviceRow {
                id: r.try_get("id")?,
                sealed_seed: r.try_get("secret")?,
                last_used_step: r.try_get("totp_last_used_step")?,
            })
        })
        .transpose()
    }

    /// Whether the user has a confirmed authenticator.
    ///
    /// # Errors
    /// The database error.
    pub async fn is_enrolled(&self, user_id: Uuid) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM sapiens.mfa_devices \
             WHERE user_id = $1 AND device_type = 'totp' AND status = 'active' \
               AND verified_at IS NOT NULL AND (metadata->>'deleted_at') IS NULL)",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
    }

    /// The sealed seed of the most recently confirmed TOTP device of any user,
    /// with its owner (the seal is bound to them), or `None` when no confirmed
    /// seed is stored yet. The newest one is the likeliest to be sealed under
    /// the key the service runs with now.
    ///
    /// # Errors
    /// The database error.
    pub async fn newest_confirmed_sealed_seed(
        &self,
    ) -> Result<Option<(Uuid, String)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT user_id, secret FROM sapiens.mfa_devices \
             WHERE device_type = 'totp' AND status = 'active' AND verified_at IS NOT NULL \
               AND secret IS NOT NULL AND (metadata->>'deleted_at') IS NULL \
             ORDER BY verified_at DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
    }

    /// Start (or restart) an enrolment: drop the user's unconfirmed TOTP
    /// devices and store a new one with `sealed_seed`, unconfirmed. Without a
    /// `device_name` the device is called `default_name`, numbered from 2 when
    /// that name is taken.
    ///
    /// Holds three device rules in the user's lock: one confirmed TOTP device
    /// per user (`single_active_totp`), at most [`MAX_DEVICES`] active devices
    /// (`max_devices`), and distinct device names per user (`unique_device_name`,
    /// which the database also holds over every row, retired ones included).
    ///
    /// # Errors
    /// The database error; a refusal is the inner `Err`.
    pub async fn replace_pending_totp_device(
        &self,
        user_id: Uuid,
        device_name: Option<&str>,
        default_name: &str,
        sealed_seed: &str,
        client: &ClientInfo,
    ) -> Result<Result<Uuid, EnrolRefusal>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        if !lock_user(&mut tx, user_id).await? {
            return Ok(Err(EnrolRefusal::UserNotFound));
        }
        let enrolled: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM sapiens.mfa_devices WHERE user_id = $1 AND device_type = 'totp' \
               AND status = 'active' AND verified_at IS NOT NULL AND (metadata->>'deleted_at') IS NULL)",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        if enrolled {
            return Ok(Err(EnrolRefusal::AlreadyEnrolled));
        }
        // An unconfirmed enrolment never checked a code and holds no backup
        // codes or challenges: restarting removes it rather than keeping a
        // device that was never one.
        delete_unconfirmed_totp(&mut tx, user_id).await?;
        let devices: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM sapiens.mfa_devices \
             WHERE user_id = $1 AND status = 'active' AND (metadata->>'deleted_at') IS NULL",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        if devices >= MAX_DEVICES {
            return Ok(Err(EnrolRefusal::TooManyDevices));
        }
        let taken: Vec<String> = sqlx::query_scalar(
            "SELECT device_name FROM sapiens.mfa_devices WHERE user_id = $1 AND device_name IS NOT NULL",
        )
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
        let name = match device_name {
            Some(name) if taken.iter().any(|t| t == name) => {
                return Ok(Err(EnrolRefusal::DuplicateName))
            }
            Some(name) => name.to_string(),
            None => {
                let candidates = std::iter::once(default_name.to_string())
                    .chain((2..=MAX_DEVICES + 1).map(|n| format!("{default_name} {n}")));
                let Some(free) = candidates.into_iter().find(|c| !taken.contains(c)) else {
                    return Ok(Err(EnrolRefusal::DuplicateName));
                };
                free
            }
        };
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO sapiens.mfa_devices \
               (user_id, device_type, device_name, secret, enrollment_ip, enrollment_user_agent, \
                enrollment_method, requires_verification, is_primary, status) \
             VALUES ($1, 'totp', $2, $3, $4, $5, 'self_service', TRUE, TRUE, 'active') RETURNING id",
        )
        .bind(user_id)
        .bind(&name)
        .bind(sealed_seed)
        .bind(client.ip_column())
        .bind(client.user_agent_column())
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Ok(id))
    }

    /// Count a code attempt against `device_id` before the code is checked, so
    /// parallel guesses share one budget. A locked device refuses the claim.
    ///
    /// # Errors
    /// The database error.
    pub async fn claim_code_attempt(&self, device_id: Uuid) -> Result<AttemptClaim, sqlx::Error> {
        let attempts: Option<i32> = sqlx::query_scalar(
            "UPDATE sapiens.mfa_devices SET verification_attempts = verification_attempts + 1 \
             WHERE id = $1 AND (locked_until IS NULL OR locked_until <= now()) \
             RETURNING verification_attempts",
        )
        .bind(device_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(attempts.map_or(AttemptClaim::Locked, AttemptClaim::Claimed))
    }

    /// Record a refused code. Once [`MAX_CODE_ATTEMPTS`] attempts have been
    /// claimed since the last success, lock the device for [`LOCK_MINUTES`]
    /// and start counting again. Answers whether the device is now locked.
    ///
    /// # Errors
    /// The database error.
    pub async fn record_code_failure(&self, device_id: Uuid) -> Result<bool, sqlx::Error> {
        let locked: Option<bool> = sqlx::query_scalar(
            "UPDATE sapiens.mfa_devices SET \
               failed_verifications = failed_verifications + 1, \
               locked_at = CASE WHEN verification_attempts >= $2 THEN now() ELSE locked_at END, \
               locked_until = CASE WHEN verification_attempts >= $2 THEN now() + make_interval(mins => $3) ELSE locked_until END, \
               lock_reason = CASE WHEN verification_attempts >= $2 THEN 'too many refused codes' ELSE lock_reason END, \
               verification_attempts = CASE WHEN verification_attempts >= $2 THEN 0 ELSE verification_attempts END \
             WHERE id = $1 \
             RETURNING locked_until IS NOT NULL AND locked_until > now()",
        )
        .bind(device_id)
        .bind(MAX_CODE_ATTEMPTS)
        .bind(LOCK_MINUTES)
        .fetch_optional(&self.pool)
        .await?;
        Ok(locked.unwrap_or(false))
    }

    /// Accept a code of `step` on a confirmed device: a compare-and-set that
    /// succeeds only when `step` is later than the last accepted one, so one
    /// code is accepted once even when two requests carry it at the same time.
    /// Answers `false` for a replay.
    ///
    /// # Errors
    /// The database error.
    pub async fn accept_code(&self, device_id: Uuid, step: i64) -> Result<bool, sqlx::Error> {
        let done = sqlx::query(
            "UPDATE sapiens.mfa_devices SET \
               totp_last_used_step = $2, verification_attempts = 0, \
               successful_verifications = successful_verifications + 1, usage_count = usage_count + 1, \
               last_used = now(), last_used_at = now() \
             WHERE id = $1 AND verified_at IS NOT NULL AND (metadata->>'deleted_at') IS NULL \
               AND (totp_last_used_step IS NULL OR totp_last_used_step < $2)",
        )
        .bind(device_id)
        .bind(step)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Confirm a pending device with a code of `step`, store its first batch of
    /// backup-code hashes, and turn two-factor on, in one transaction.
    ///
    /// # Errors
    /// The database error.
    pub async fn activate_with_backup_codes(
        &self,
        user_id: Uuid,
        device_id: Uuid,
        step: i64,
        code_hashes: &[String],
        client: &ClientInfo,
    ) -> Result<ActivationOutcome, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        let outcome =
            Self::activate_on(&mut tx, user_id, device_id, step, code_hashes, client).await?;
        if outcome == ActivationOutcome::Activated {
            tx.commit().await?;
        }
        Ok(outcome)
    }

    /// The same as [`Self::activate_with_backup_codes`], on the caller's
    /// transaction. Any answer but `Activated` has written nothing.
    ///
    /// # Errors
    /// The database error.
    pub async fn activate_on(
        conn: &mut PgConnection,
        user_id: Uuid,
        device_id: Uuid,
        step: i64,
        code_hashes: &[String],
        client: &ClientInfo,
    ) -> Result<ActivationOutcome, sqlx::Error> {
        if !lock_user(&mut *conn, user_id).await? {
            return Ok(ActivationOutcome::NotPending);
        }
        let row: Option<(Option<i64>,)> = sqlx::query_as(
            "SELECT totp_last_used_step FROM sapiens.mfa_devices \
             WHERE id = $1 AND user_id = $2 AND status = 'active' AND verified_at IS NULL \
               AND (metadata->>'deleted_at') IS NULL",
        )
        .bind(device_id)
        .bind(user_id)
        .fetch_optional(&mut *conn)
        .await?;
        let Some((last_used,)) = row else {
            return Ok(ActivationOutcome::NotPending);
        };
        if last_used.is_some_and(|used| step <= used) {
            return Ok(ActivationOutcome::Replayed);
        }
        sqlx::query(
            "UPDATE sapiens.mfa_devices SET \
               totp_last_used_step = $2, verification_attempts = 0, verified_at = now(), \
               successful_verifications = successful_verifications + 1, usage_count = usage_count + 1, \
               last_used = now(), last_used_at = now(), backup_codes_generated = TRUE \
             WHERE id = $1",
        )
        .bind(device_id)
        .bind(step)
        .execute(&mut *conn)
        .await?;
        insert_backup_codes(
            &mut *conn,
            user_id,
            device_id,
            code_hashes,
            "device_enrollment",
            client,
        )
        .await?;
        set_mfa_enabled(conn, user_id, true).await?;
        Ok(ActivationOutcome::Activated)
    }

    /// The user's backup codes that can still be used: id and argon2id hash.
    ///
    /// # Errors
    /// The database error.
    pub async fn usable_backup_codes(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, code_hash FROM sapiens.mfa_backup_codes \
             WHERE user_id = $1 AND is_consumed = FALSE AND is_revoked = FALSE AND expires_at > now() \
               AND algorithm_version = $2 AND (metadata->>'deleted_at') IS NULL \
             ORDER BY code_index",
        )
        .bind(user_id)
        .bind(BACKUP_CODE_ALGORITHM)
        .fetch_all(&self.pool)
        .await
    }

    /// How many backup codes the user can still use.
    ///
    /// # Errors
    /// The database error.
    pub async fn remaining_backup_codes(&self, user_id: Uuid) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM sapiens.mfa_backup_codes \
             WHERE user_id = $1 AND is_consumed = FALSE AND is_revoked = FALSE AND expires_at > now() \
               AND algorithm_version = $2 AND (metadata->>'deleted_at') IS NULL",
        )
        .bind(user_id)
        .bind(BACKUP_CODE_ALGORITHM)
        .fetch_one(&self.pool)
        .await
    }

    /// Mark a backup code used: a compare-and-set, so a code is consumed once
    /// even when two requests carry it at the same time. Answers `false` when
    /// it was used or retired meanwhile.
    ///
    /// # Errors
    /// The database error.
    pub async fn consume_backup_code(
        &self,
        code_id: Uuid,
        client: &ClientInfo,
    ) -> Result<bool, sqlx::Error> {
        let done = sqlx::query(
            "UPDATE sapiens.mfa_backup_codes SET \
               is_consumed = TRUE, used_at = now(), used_ip = $2, used_user_agent = $3, \
               successful_verification = TRUE, consumption_attempts = consumption_attempts + 1 \
             WHERE id = $1 AND is_consumed = FALSE AND is_revoked = FALSE",
        )
        .bind(code_id)
        .bind(client.ip_column())
        .bind(client.user_agent_column())
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Retire the user's usable backup codes and store a new batch of hashes.
    ///
    /// # Errors
    /// The database error; `RowNotFound` when the user is gone.
    pub async fn replace_backup_codes(
        &self,
        user_id: Uuid,
        device_id: Uuid,
        code_hashes: &[String],
        client: &ClientInfo,
    ) -> Result<(), sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        if !lock_user(&mut tx, user_id).await? {
            return Err(sqlx::Error::RowNotFound);
        }
        revoke_backup_codes(&mut tx, user_id, "replaced by a new batch").await?;
        insert_backup_codes(
            &mut tx,
            user_id,
            device_id,
            code_hashes,
            "user_initiated",
            client,
        )
        .await?;
        tx.commit().await
    }

    /// Turn two-factor off for the user: retire their TOTP devices, revoke
    /// their backup codes, end their open challenges, clear `mfa_enabled`.
    ///
    /// A retired device keeps its row for the record and gives up its name
    /// (suffixed with its id), so the name can be used again.
    ///
    /// # Errors
    /// The database error; `RowNotFound` when the user is gone.
    pub async fn disable(&self, user_id: Uuid) -> Result<(), sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        if !lock_user(&mut tx, user_id).await? {
            return Err(sqlx::Error::RowNotFound);
        }
        sqlx::query(
            "UPDATE sapiens.mfa_devices SET \
               status = CASE WHEN status = 'active' THEN 'inactive'::mfa_device_status ELSE status END, \
               device_name = left(coalesce(device_name, 'device'), 80) || ' (retired ' || left(id::text, 8) || ')', \
               metadata = jsonb_set(metadata, '{deleted_at}', to_jsonb(now())) \
             WHERE user_id = $1 AND device_type = 'totp' AND (metadata->>'deleted_at') IS NULL",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        revoke_backup_codes(&mut tx, user_id, "two-factor turned off").await?;
        Self::close_challenges_on(&mut tx, user_id, "two-factor turned off").await?;
        set_mfa_enabled(&mut tx, user_id, false).await?;
        tx.commit().await
    }

    /// Open a sign-in challenge.
    ///
    /// # Errors
    /// The database error.
    pub async fn open_challenge(&self, challenge: &NewChallenge<'_>) -> Result<(), sqlx::Error> {
        let mut conn = self.pool.acquire().await?;
        Self::open_challenge_on(&mut conn, challenge).await
    }

    /// The same as [`Self::open_challenge`], on the caller's connection.
    ///
    /// # Errors
    /// The database error.
    pub async fn open_challenge_on(
        conn: &mut PgConnection,
        challenge: &NewChallenge<'_>,
    ) -> Result<(), sqlx::Error> {
        // The duration columns count whole minutes, at least five.
        let minutes = (challenge.ttl_seconds / 60).clamp(5, 120);
        sqlx::query(
            "INSERT INTO sapiens.mfa_sessions \
               (user_id, device_id, challenge_purpose, remember_me, session_token, session_hash, \
                primary_authentication_method, mfa_required, mfa_enforced_at, verification_method, \
                verification_initiated_at, max_attempts_allowed, ip_address, user_agent, expires_at, \
                max_duration_minutes, idle_timeout_minutes, initiation_time_ms, status) \
             VALUES ($1, $2, $3::mfa_challenge_purpose, $4, $5, $6, 'password', TRUE, now(), 'totp', \
                now(), $7, $8, $9, now() + make_interval(secs => $10), $11, $11, 0, 'pending_verification')",
        )
        .bind(challenge.user_id)
        .bind(challenge.device_id)
        .bind(challenge.purpose)
        .bind(challenge.remember_me)
        .bind(challenge.handle)
        .bind(challenge.token_hash)
        .bind(challenge.max_attempts)
        .bind(challenge.client.ip_column())
        .bind(challenge.client.user_agent_column())
        .bind(f64::from(challenge.ttl_seconds))
        .bind(minutes)
        .execute(conn)
        .await?;
        Ok(())
    }

    /// The live challenge behind `token_hash` for `purpose`, without counting
    /// an attempt (for a step that checks no code).
    ///
    /// # Errors
    /// The database error.
    pub async fn live_challenge(
        &self,
        token_hash: &str,
        purpose: &str,
    ) -> Result<Option<ChallengeRow>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT id, user_id, remember_me FROM sapiens.mfa_sessions \
             WHERE session_hash = $1 AND challenge_purpose = $2::mfa_challenge_purpose \
               AND status = 'pending_verification' AND expires_at > now() \
               AND verification_attempts < max_attempts_allowed AND (metadata->>'deleted_at') IS NULL",
        )
        .bind(token_hash)
        .bind(purpose)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| challenge_row(&r)).transpose()
    }

    /// Count an attempt on the live challenge behind `token_hash`: a
    /// conditional update, so the attempt limit holds under parallel requests.
    /// `None` when there is no live challenge (unknown, expired, used, failed,
    /// or out of attempts).
    ///
    /// # Errors
    /// The database error.
    pub async fn claim_challenge_attempt(
        &self,
        token_hash: &str,
        purpose: &str,
    ) -> Result<Option<ChallengeRow>, sqlx::Error> {
        let row = sqlx::query(
            "UPDATE sapiens.mfa_sessions SET verification_attempts = verification_attempts + 1, last_activity_at = now() \
             WHERE session_hash = $1 AND challenge_purpose = $2::mfa_challenge_purpose \
               AND status = 'pending_verification' AND expires_at > now() \
               AND verification_attempts < max_attempts_allowed AND (metadata->>'deleted_at') IS NULL \
             RETURNING id, user_id, remember_me",
        )
        .bind(token_hash)
        .bind(purpose)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| challenge_row(&r)).transpose()
    }

    /// Close a challenge as failed once its attempts are spent.
    ///
    /// # Errors
    /// The database error.
    pub async fn fail_challenge_if_spent(&self, challenge_id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE sapiens.mfa_sessions SET status = 'failed', verification_success = FALSE, is_terminated = TRUE, \
               terminated_at = now(), termination_reason = 'attempts spent' \
             WHERE id = $1 AND status = 'pending_verification' AND verification_attempts >= max_attempts_allowed",
        )
        .bind(challenge_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Close a challenge as verified by `method` (`totp` or `backup_code`): a
    /// compare-and-set, so a challenge completes once. Answers `false` when it
    /// was completed or closed meanwhile.
    ///
    /// # Errors
    /// The database error.
    pub async fn complete_challenge(
        &self,
        challenge_id: Uuid,
        method: &str,
    ) -> Result<bool, sqlx::Error> {
        let mut conn = self.pool.acquire().await?;
        Self::complete_challenge_on(&mut conn, challenge_id, method).await
    }

    /// The same as [`Self::complete_challenge`], on the caller's connection:
    /// in one transaction with the session it opens, under the account lock, an
    /// ending of the account's sessions comes before both or after both.
    ///
    /// # Errors
    /// The database error.
    pub async fn complete_challenge_on(
        conn: &mut PgConnection,
        challenge_id: Uuid,
        method: &str,
    ) -> Result<bool, sqlx::Error> {
        let done = sqlx::query(
            "UPDATE sapiens.mfa_sessions SET status = 'verified', verification_success = TRUE, \
               verification_completed_at = now(), verification_method = $2::mfa_verification_method \
             WHERE id = $1 AND status = 'pending_verification' AND expires_at > now()",
        )
        .bind(challenge_id)
        .bind(method)
        .execute(conn)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    /// Take back what sign-ins still held for a second step have reached: their
    /// challenges, and an authenticator that was never confirmed. Whoever set
    /// that one up may have known only the credentials this ending takes away.
    /// The caller's transaction holds the account lock.
    ///
    /// # Errors
    /// The database error.
    pub async fn end_held_sign_ins_on(
        conn: &mut PgConnection,
        user_id: Uuid,
    ) -> Result<(), sqlx::Error> {
        Self::close_challenges_on(&mut *conn, user_id, "the account's sessions were ended").await?;
        delete_unconfirmed_totp(conn, user_id).await
    }

    /// Close every challenge of an account that still waits for its second
    /// step. The caller's transaction holds the account lock.
    ///
    /// # Errors
    /// The database error.
    pub async fn close_challenges_on(
        conn: &mut PgConnection,
        user_id: Uuid,
        reason: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE sapiens.mfa_sessions SET status = 'terminated', is_terminated = TRUE, terminated_at = now(), \
               termination_reason = $2 \
             WHERE user_id = $1 AND status = 'pending_verification'",
        )
        .bind(user_id)
        .bind(reason)
        .execute(conn)
        .await?;
        Ok(())
    }
}

fn challenge_row(row: &sqlx::postgres::PgRow) -> Result<ChallengeRow, sqlx::Error> {
    Ok(ChallengeRow {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        remember_me: row.try_get("remember_me")?,
    })
}

async fn delete_unconfirmed_totp(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM sapiens.mfa_devices \
         WHERE user_id = $1 AND device_type = 'totp' AND verified_at IS NULL AND (metadata->>'deleted_at') IS NULL",
    )
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Lock the user's row for the transaction; `false` when there is no live user.
async fn lock_user(conn: &mut PgConnection, user_id: Uuid) -> Result<bool, sqlx::Error> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM users WHERE id = $1 AND (metadata->>'deleted_at') IS NULL FOR NO KEY UPDATE",
    )
    .bind(user_id)
    .fetch_optional(conn)
    .await?;
    Ok(found.is_some())
}

async fn revoke_backup_codes(
    conn: &mut PgConnection,
    user_id: Uuid,
    reason: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sapiens.mfa_backup_codes SET is_revoked = TRUE, revoked_at = now(), revocation_reason = $2 \
         WHERE user_id = $1 AND is_consumed = FALSE AND is_revoked = FALSE AND (metadata->>'deleted_at') IS NULL",
    )
    .bind(user_id)
    .bind(reason)
    .execute(conn)
    .await?;
    Ok(())
}

async fn insert_backup_codes(
    conn: &mut PgConnection,
    user_id: Uuid,
    device_id: Uuid,
    code_hashes: &[String],
    method: &str,
    client: &ClientInfo,
) -> Result<(), sqlx::Error> {
    let batch = Uuid::new_v4();
    for (index, hash) in (1_i32..).zip(code_hashes) {
        sqlx::query(
            "INSERT INTO sapiens.mfa_backup_codes \
               (user_id, device_id, batch_id, code_hash, code_index, generation_method, generation_ip, \
                algorithm_version, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6::generation_method, $7, $8, now() + make_interval(days => $9))",
        )
        .bind(user_id)
        .bind(device_id)
        .bind(batch)
        .bind(hash)
        .bind(index)
        .bind(method)
        .bind(client.ip_column())
        .bind(BACKUP_CODE_ALGORITHM)
        .bind(BACKUP_CODE_LIFETIME_DAYS)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Mirror the two-factor state onto the user's settings (creating the row a
/// user without settings lacks). The device rows stay the source of truth.
async fn set_mfa_enabled(
    conn: &mut PgConnection,
    user_id: Uuid,
    enabled: bool,
) -> Result<(), sqlx::Error> {
    let updated = sqlx::query(
        "UPDATE sapiens.user_settings SET mfa_enabled = $2 WHERE user_id = $1 AND (metadata->>'deleted_at') IS NULL",
    )
    .bind(user_id)
    .bind(enabled)
    .execute(&mut *conn)
    .await?;
    if updated.rows_affected() == 0 {
        sqlx::query("INSERT INTO sapiens.user_settings (user_id, mfa_enabled) VALUES ($1, $2)")
            .bind(user_id)
            .bind(enabled)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
