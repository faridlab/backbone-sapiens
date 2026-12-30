//! What a presented refresh token leads to: the decision, without its effects.
//!
//! A sign-in is a chain of session rows, one per refresh token, of which at
//! most one is live. A spent token presented again is either a client that never
//! got its answer or somebody holding a stolen token. Nothing in the request
//! tells the two apart, so the decision rests on two facts: how long ago the
//! token was spent, and whether its successor has been refreshed with. (That a
//! successor's access token was used is not known here.)

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::domain::entity::{DeviceType, Session, SessionEndReason};

/// A session row to open: the first of a sign-in, or the successor of one.
pub struct NewSession<'a> {
    /// The row's id; the first row of a sign-in also names its family with it.
    pub id: Uuid,
    /// The sign-in the row belongs to, and the `sid` of its access tokens.
    pub family_id: Uuid,
    /// The account.
    pub user_id: Uuid,
    /// The refresh token, hashed.
    pub token_hash: &'a str,
    /// When the refresh token stops working.
    pub expires_at: DateTime<Utc>,
    /// The device the person signed in on.
    pub device_type: DeviceType,
    /// Whether the person asked to stay signed in.
    pub remember_me: bool,
    /// The audit metadata.
    pub metadata: &'a serde_json::Value,
}

/// The time limits a rotation is judged by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationLimits {
    /// How long a session may go unused.
    pub idle: Duration,
    /// How long a spent token may be presented again by a client that lost the
    /// answer. Zero turns the retry off.
    pub retry_grace: Duration,
}

/// What to do with a presented refresh token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationStep {
    /// The token is live: replace its row with a successor.
    Rotate,
    /// The token was spent moments ago and its successor has not been refreshed with:
    /// replace that successor, so the chain still has one live row.
    ReplaceUnseen {
        /// The live row to supersede.
        successor: Uuid,
    },
    /// The session ran out, for this reason.
    RanOut(SessionEndReason),
    /// A spent or ended token: end the whole sign-in.
    Replay,
}

/// Whether a token spent at `spent_at` may still come from a client that lost
/// the answer. Either way round: a clock set back must not stretch the grace.
#[must_use]
pub fn in_grace(spent_at: DateTime<Utc>, retry_grace: Duration, now: DateTime<Utc>) -> bool {
    retry_grace > Duration::zero() && now.signed_duration_since(spent_at).abs() <= retry_grace
}

/// The step for `presented`, whose `replaced_by` names `successor`, at `now`.
#[must_use]
pub fn next_rotation(
    presented: &Session,
    successor: Option<&Session>,
    limits: RotationLimits,
    now: DateTime<Utc>,
) -> RotationStep {
    if let Some(spent_at) = presented.revoked_at {
        let superseded = matches!(presented.end_reason, None | Some(SessionEndReason::Rotated));
        return match successor {
            Some(next)
                if superseded
                    && in_grace(spent_at, limits.retry_grace, now)
                    && presented.replaced_by == Some(next.id)
                    && next.family_id == presented.family_id
                    && next.revoked_at.is_none()
                    && next.metadata.deleted_at.is_none()
                    && next.expires_at > now =>
            {
                RotationStep::ReplaceUnseen { successor: next.id }
            }
            _ => RotationStep::Replay,
        };
    }
    // A deleted row is over, though nothing stamped its end.
    if presented.metadata.deleted_at.is_some() {
        return RotationStep::Replay;
    }
    if presented.expires_at <= now {
        return RotationStep::RanOut(SessionEndReason::Expired);
    }
    // Rows from before activity was tracked fall back to their creation time.
    let last_active = presented.last_activity.or(presented.metadata.created_at);
    if last_active.is_some_and(|at| now.signed_duration_since(at) > limits.idle) {
        return RotationStep::RanOut(SessionEndReason::IdleTimeout);
    }
    RotationStep::Rotate
}

#[cfg(test)]
#[path = "session_rotation_tests.rs"]
mod tests;
