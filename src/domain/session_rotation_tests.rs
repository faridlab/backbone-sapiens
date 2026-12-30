use super::*;
use crate::domain::entity::{DeviceType, SessionStatus};

const GRACE: Duration = Duration::seconds(30);
const LIMITS: RotationLimits = RotationLimits {
    idle: Duration::days(7),
    retry_grace: GRACE,
};

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default()
}

fn live() -> Session {
    let mut session = Session::new(
        Uuid::from_u128(1),
        "a".repeat(64),
        now() + Duration::days(30),
        false,
        DeviceType::Web,
        SessionStatus::Active,
    );
    session.last_activity = Some(now());
    session
}

/// A token spent `ago`, and the live successor that replaced it.
fn spent(ago: Duration) -> (Session, Session) {
    let mut old = live();
    let mut next = live();
    next.family_id = old.family_id;
    old.revoked_at = Some(now() - ago);
    old.status = SessionStatus::Revoked;
    old.replaced_by = Some(next.id);
    old.end_reason = Some(SessionEndReason::Rotated);
    (old, next)
}

fn step(presented: &Session, successor: Option<&Session>) -> RotationStep {
    next_rotation(presented, successor, LIMITS, now())
}

#[test]
fn a_live_token_rotates() {
    assert_eq!(step(&live(), None), RotationStep::Rotate);
}

#[test]
fn a_token_past_its_expiry_ran_out() {
    let mut session = live();
    session.expires_at = now();
    assert_eq!(
        step(&session, None),
        RotationStep::RanOut(SessionEndReason::Expired)
    );
}

#[test]
fn an_unused_token_ran_out_by_its_activity_or_else_by_its_creation() {
    let long_ago = now() - Duration::days(7) - Duration::seconds(1);
    let mut by_activity = live();
    by_activity.last_activity = Some(long_ago);
    let mut by_creation = live();
    by_creation.last_activity = None;
    by_creation.metadata.created_at = Some(long_ago);
    for session in [by_activity, by_creation] {
        assert_eq!(
            step(&session, None),
            RotationStep::RanOut(SessionEndReason::IdleTimeout)
        );
    }
}

#[test]
fn a_spent_token_within_the_grace_replaces_its_unseen_successor() {
    let (old, next) = spent(GRACE);
    assert_eq!(
        step(&old, Some(&next)),
        RotationStep::ReplaceUnseen { successor: next.id }
    );
    // A host's own rotation may record no reason; it counts all the same.
    let (mut old, next) = spent(GRACE);
    old.end_reason = None;
    assert_eq!(
        step(&old, Some(&next)),
        RotationStep::ReplaceUnseen { successor: next.id }
    );
}

#[test]
fn a_spent_token_after_the_grace_is_a_replay() {
    let (old, next) = spent(GRACE + Duration::milliseconds(1));
    assert_eq!(step(&old, Some(&next)), RotationStep::Replay);
}

#[test]
fn a_grace_of_zero_turns_the_retry_off() {
    let (old, next) = spent(Duration::zero());
    let limits = RotationLimits {
        retry_grace: Duration::zero(),
        ..LIMITS
    };
    assert_eq!(
        next_rotation(&old, Some(&next), limits, now()),
        RotationStep::Replay
    );
}

#[test]
fn a_successor_that_was_used_ended_or_belongs_elsewhere_makes_it_a_replay() {
    let (old, mut used) = spent(Duration::seconds(1));
    used.revoked_at = Some(now());
    let (stranger_old, mut stranger) = spent(Duration::seconds(1));
    stranger.family_id = Uuid::from_u128(9);
    let (expired_old, mut expired) = spent(Duration::seconds(1));
    expired.expires_at = now();
    assert_eq!(step(&old, Some(&used)), RotationStep::Replay);
    assert_eq!(step(&stranger_old, Some(&stranger)), RotationStep::Replay);
    assert_eq!(step(&expired_old, Some(&expired)), RotationStep::Replay);
    assert_eq!(step(&old, None), RotationStep::Replay);
}

#[test]
fn a_token_ended_for_any_other_reason_gets_no_grace() {
    for reason in [
        SessionEndReason::SignedOut,
        SessionEndReason::CredentialsChanged,
        SessionEndReason::Replayed,
    ] {
        let (mut old, next) = spent(Duration::seconds(1));
        old.end_reason = Some(reason);
        assert_eq!(step(&old, Some(&next)), RotationStep::Replay, "{reason}");
    }
}

#[test]
fn a_clock_set_back_does_not_stretch_the_grace() {
    let (old, next) = spent(-Duration::seconds(31));
    assert_eq!(step(&old, Some(&next)), RotationStep::Replay);
}

#[test]
fn a_deleted_row_counts_as_ended() {
    let mut deleted = live();
    deleted.metadata.deleted_at = Some(now());
    assert_eq!(step(&deleted, None), RotationStep::Replay);

    let (old, mut next) = spent(Duration::seconds(1));
    next.metadata.deleted_at = Some(now());
    assert_eq!(step(&old, Some(&next)), RotationStep::Replay);
}
