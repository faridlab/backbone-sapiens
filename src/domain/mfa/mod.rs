//! Two-factor sign-in, the pure half: RFC 6238 one-time passwords, the backup
//! codes, and the policy decision of what a sign-in needs next.
//!
//! Nothing here reads the clock, the database, the environment or a random
//! source of its own: the caller passes the time and the random generator in,
//! so every rule is checked by a plain unit test (the effects live in
//! `application::service::mfa_service` and `infrastructure::persistence::mfa_repository`).

pub mod backup_code;
pub mod sign_in;
pub mod totp;

pub use backup_code::{
    BackupCode, BackupCodeError, BACKUP_CODE_ALPHABET, BACKUP_CODE_COUNT, BACKUP_CODE_LEN,
};
pub use sign_in::{next_step, MfaRequirement, SignInStep};
pub use totp::{TotpCode, TotpCodeError, TotpRejection, TotpSeed, TotpSeedError};
