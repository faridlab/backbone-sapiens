//! The hand-written half of the triggers of `WorkflowStep` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct WorkflowStepTriggersImpl;

#[async_trait]
impl WorkflowStepTriggers for WorkflowStepTriggersImpl {
    /// `after_step_complete` (workflow.hook.yaml:245): `set: completed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_complete__set_completed_at(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_complete` (workflow.hook.yaml:245): `calculate_step_duration()` — no `calculate_step_duration` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_complete__calculate_step_duration(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_complete` (workflow.hook.yaml:245): `update_workflow_progress()` — no `update_workflow_progress` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_complete__update_workflow_progress(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_complete` (workflow.hook.yaml:245): `execute_next_step()` — no `execute_next_step` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_complete__execute_next_step(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_complete` (workflow.hook.yaml:245): `check_workflow_completion()` — no `check_workflow_completion` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_complete__check_workflow_completion(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_complete` (workflow.hook.yaml:245): `emit: WorkflowStepCompletedEvent(id: id, workflow_id: workflow_id, step_number: step_number, completed_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_complete__emit_workflow_step_completed_event(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_retry` (workflow.hook.yaml:306): `increment_retry_count()` — no `increment_retry_count` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_retry__increment_retry_count(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_step_retry` (workflow.hook.yaml:306): `reset_step_status()` — no `reset_step_status` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_step_retry__reset_step_status(&self, _ctx: &WriteCtx, _e: &WorkflowStep) -> ServiceResult<()> {
        Ok(())
    }

}