//! The hand-written half of the triggers of `Workflow` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct WorkflowTriggersImpl;

#[async_trait]
impl WorkflowTriggers for WorkflowTriggersImpl {
    /// `after_workflow_start` (workflow.hook.yaml:226): `set: started_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_start__set_started_at(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_start` (workflow.hook.yaml:226): `create_workflow_steps()` — no `create_workflow_steps` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_start__create_workflow_steps(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_start` (workflow.hook.yaml:226): `initialize_workflow_context()` — no `initialize_workflow_context` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_start__initialize_workflow_context(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_start` (workflow.hook.yaml:226): `execute_first_step()` — no `execute_first_step` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_start__execute_first_step(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_start` (workflow.hook.yaml:226): `emit: WorkflowStartedEvent(id: id, workflow_type: workflow_type, initiator_id: initiator_id, started_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_start__emit_workflow_started_event(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_complete` (workflow.hook.yaml:267): `set: completed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_complete__set_completed_at(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_complete` (workflow.hook.yaml:267): `calculate_workflow_duration()` — no `calculate_workflow_duration` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_complete__calculate_workflow_duration(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_complete` (workflow.hook.yaml:267): `generate_completion_summary()` — no `generate_completion_summary` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_complete__generate_completion_summary(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_complete` (workflow.hook.yaml:267): `notify_workflow_participants()` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_complete__notify_workflow_participants(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_complete` (workflow.hook.yaml:267): `emit: WorkflowCompletedEvent(id: id, workflow_type: workflow_type, status: status, completed_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_complete__emit_workflow_completed_event(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_fail` (workflow.hook.yaml:287): `set: failed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_fail__set_failed_at(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_fail` (workflow.hook.yaml:287): `set: error_message = $context.error_message` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_fail__set_error_message(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_fail` (workflow.hook.yaml:287): `handle_workflow_failure()` — no `handle_workflow_failure` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_fail__handle_workflow_failure(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_fail` (workflow.hook.yaml:287): `notify_administrators()` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_fail__notify_administrators(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_fail` (workflow.hook.yaml:287): `emit: WorkflowFailedEvent(id: id, error_message: $context.error_message, failed_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_fail__emit_workflow_failed_event(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_timeout` (workflow.hook.yaml:297): `set: status = 'expired'` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_timeout__set_status(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_timeout` (workflow.hook.yaml:297): `handle_workflow_timeout()` — no `handle_workflow_timeout` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_timeout__handle_workflow_timeout(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_timeout` (workflow.hook.yaml:297): `notify_workflow_participants()` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_timeout__notify_workflow_participants(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_timeout` (workflow.hook.yaml:297): `emit: WorkflowTimeoutEvent(id: id, timed_out_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_timeout__emit_workflow_timeout_event(&self, _ctx: &WriteCtx, _e: &Workflow) -> ServiceResult<()> {
        Ok(())
    }

}