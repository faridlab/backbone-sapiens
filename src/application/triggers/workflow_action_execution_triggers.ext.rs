//! The hand-written half of the triggers of `WorkflowActionExecution` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct WorkflowActionExecutionTriggersImpl;

#[async_trait]
impl WorkflowActionExecutionTriggers for WorkflowActionExecutionTriggersImpl {
    /// `after_action_execution_complete` (workflow.hook.yaml:256): `set: completed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_action_execution_complete__set_completed_at(&self, _ctx: &WriteCtx, _e: &WorkflowActionExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_action_execution_complete` (workflow.hook.yaml:256): `calculate_action_duration()` — no `calculate_action_duration` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_action_execution_complete__calculate_action_duration(&self, _ctx: &WriteCtx, _e: &WorkflowActionExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_action_execution_complete` (workflow.hook.yaml:256): `update_execution_progress()` — no `update_execution_progress` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_action_execution_complete__update_execution_progress(&self, _ctx: &WriteCtx, _e: &WorkflowActionExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_action_execution_complete` (workflow.hook.yaml:256): `execute_next_action()` — no `execute_next_action` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_action_execution_complete__execute_next_action(&self, _ctx: &WriteCtx, _e: &WorkflowActionExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_action_execution_complete` (workflow.hook.yaml:256): `check_execution_completion()` — no `check_execution_completion` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_action_execution_complete__check_execution_completion(&self, _ctx: &WriteCtx, _e: &WorkflowActionExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_action_execution_complete` (workflow.hook.yaml:256): `emit: WorkflowActionExecutionCompletedEvent(id: id, action_type: action_type, completed_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_action_execution_complete__emit_workflow_action_execution_completed_event(&self, _ctx: &WriteCtx, _e: &WorkflowActionExecution) -> ServiceResult<()> {
        Ok(())
    }

}