//! What a sign-in needs after the password: the decision, without its effects.
//!
//! The module decides from two facts: whether the user has an enrolled
//! authenticator, and what the host's policy requires of this user. The host
//! decides who must use two-factor (an `MfaPolicy`); the module enforces it.

use chrono::{DateTime, Utc};

/// What the host's policy requires of one user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfaRequirement {
    /// Two-factor is the user's choice. An enrolled user is still challenged:
    /// enrolment is the opt-in.
    Optional,
    /// The user must enrol. Until `grace_until` passes they sign in and are
    /// told enrolment is due; after it, sign-in waits for enrolment.
    /// `None` means no grace at all.
    Required {
        /// The end of the grace period, if there is one.
        grace_until: Option<DateTime<Utc>>,
    },
}

/// The step a sign-in takes once the password is right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInStep {
    /// Issue the tokens. `enrolment_due` carries the end of a running grace
    /// period, so the client can ask the user to enrol before it ends.
    Tokens {
        /// When a required enrolment stops being optional.
        enrolment_due: Option<DateTime<Utc>>,
    },
    /// Ask for a code from the enrolled authenticator (or a backup code).
    SecondFactor,
    /// Hold the sign-in until the user enrols an authenticator.
    Enrolment,
}

/// The step after the password, for a user who is `enrolled` or not, under
/// `requirement`, at `now`.
#[must_use]
pub fn next_step(enrolled: bool, requirement: MfaRequirement, now: DateTime<Utc>) -> SignInStep {
    if enrolled {
        return SignInStep::SecondFactor;
    }
    match requirement {
        MfaRequirement::Optional => SignInStep::Tokens {
            enrolment_due: None,
        },
        MfaRequirement::Required {
            grace_until: Some(until),
        } if now < until => SignInStep::Tokens {
            enrolment_due: Some(until),
        },
        MfaRequirement::Required { .. } => SignInStep::Enrolment,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 6, 12, 0, 0)
            .single()
            .expect("a valid instant")
    }

    #[test]
    fn an_enrolled_user_is_always_challenged() {
        for requirement in [
            MfaRequirement::Optional,
            MfaRequirement::Required { grace_until: None },
            MfaRequirement::Required {
                grace_until: Some(now() + Duration::days(30)),
            },
        ] {
            assert_eq!(
                next_step(true, requirement, now()),
                SignInStep::SecondFactor
            );
        }
    }

    #[test]
    fn an_optional_user_without_a_device_signs_in() {
        assert_eq!(
            next_step(false, MfaRequirement::Optional, now()),
            SignInStep::Tokens {
                enrolment_due: None
            }
        );
    }

    #[test]
    fn a_required_user_inside_the_grace_signs_in_and_is_told_when_it_ends() {
        let until = now() + Duration::days(30);
        assert_eq!(
            next_step(
                false,
                MfaRequirement::Required {
                    grace_until: Some(until)
                },
                now()
            ),
            SignInStep::Tokens {
                enrolment_due: Some(until)
            }
        );
    }

    #[test]
    fn a_required_user_past_the_grace_must_enrol() {
        let ended = now() - Duration::seconds(1);
        assert_eq!(
            next_step(
                false,
                MfaRequirement::Required {
                    grace_until: Some(ended)
                },
                now()
            ),
            SignInStep::Enrolment
        );
        // The instant the grace ends counts as past it.
        assert_eq!(
            next_step(
                false,
                MfaRequirement::Required {
                    grace_until: Some(now())
                },
                now()
            ),
            SignInStep::Enrolment
        );
    }

    #[test]
    fn a_required_user_without_grace_must_enrol() {
        assert_eq!(
            next_step(false, MfaRequirement::Required { grace_until: None }, now()),
            SignInStep::Enrolment
        );
    }
}
