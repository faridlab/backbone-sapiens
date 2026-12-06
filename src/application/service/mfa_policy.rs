//! The host's say in two-factor sign-in: who must enrol, and by when.
//!
//! The module owns the mechanism (enrolment, codes, the sign-in challenge);
//! the composing service owns the policy. It implements [`MfaPolicy`] and
//! hands it to `SapiensModuleBuilder::with_mfa_policy` (or
//! `AuthService::with_mfa_policy`). The module asks it once per sign-in, after
//! the password is right and only for a user who has not enrolled; an enrolled
//! user is always challenged, whatever the policy says.
//!
//! ```ignore
//! struct StaffPolicy { rollout: DateTime<Utc> }
//!
//! #[async_trait::async_trait]
//! impl MfaPolicy for StaffPolicy {
//!     async fn requirement(&self, who: &MfaSubject<'_>) -> Result<MfaRequirement, MfaPolicyError> {
//!         if who.roles.iter().any(|r| r == "admin" || r == "owner") {
//!             Ok(MfaRequirement::Required { grace_until: Some(self.rollout + Duration::days(30)) })
//!         } else {
//!             Ok(MfaRequirement::Optional)
//!         }
//!     }
//! }
//! ```

use uuid::Uuid;

pub use crate::domain::mfa::MfaRequirement;

/// The user a sign-in is for, as the policy sees them.
#[derive(Debug, Clone, Copy)]
pub struct MfaSubject<'a> {
    /// The user's id in this module.
    pub user_id: Uuid,
    /// The address they signed in with.
    pub email: &'a str,
    /// The role names this module holds for them (a host whose roles live
    /// elsewhere looks them up by `user_id`).
    pub roles: &'a [String],
}

/// A policy that could not decide; the sign-in is refused rather than let
/// through without the check.
#[derive(Debug, thiserror::Error)]
#[error("the two-factor policy could not decide: {0}")]
pub struct MfaPolicyError(pub String);

/// Decides what two-factor requires of a user signing in.
#[async_trait::async_trait]
pub trait MfaPolicy: Send + Sync {
    /// What two-factor requires of `subject`.
    ///
    /// # Errors
    /// An [`MfaPolicyError`] when the policy cannot decide (its own lookup
    /// failed); the sign-in then fails closed.
    async fn requirement(&self, subject: &MfaSubject<'_>)
        -> Result<MfaRequirement, MfaPolicyError>;
}

/// The default policy: two-factor is every user's choice.
#[derive(Debug, Clone, Copy, Default)]
pub struct OptionalMfa;

#[async_trait::async_trait]
impl MfaPolicy for OptionalMfa {
    async fn requirement(
        &self,
        _subject: &MfaSubject<'_>,
    ) -> Result<MfaRequirement, MfaPolicyError> {
        Ok(MfaRequirement::Optional)
    }
}
