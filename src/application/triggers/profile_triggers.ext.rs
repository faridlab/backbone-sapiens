//! The hand-written half of the triggers of `Profile` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct ProfileTriggersImpl;

#[async_trait]
impl ProfileTriggers for ProfileTriggersImpl {
    /// `after_update` (profile.hook.yaml:124): `emit: ProfileUpdatedEvent(user_id: user_id, updated_fields: $changed_fields)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update__emit_profile_updated_event(&self, _ctx: &WriteCtx, _old: &Profile, _e: &Profile) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_update_profile_picture_url` (profile.hook.yaml:129): `trigger: process_profile_picture` — no `process_profile_picture` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_update_profile_picture_url__process_profile_picture(&self, _ctx: &WriteCtx, _old: &Profile, _e: &Profile) -> ServiceResult<()> {
        Ok(())
    }

}