//! The hand-written half of the triggers of `WorkflowExecution` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct WorkflowExecutionTriggersImpl;

#[async_trait]
impl WorkflowExecutionTriggers for WorkflowExecutionTriggersImpl {
    /// `after_workflow_execution_start` (workflow.hook.yaml:236): `set: started_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_start__set_started_at(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_start` (workflow.hook.yaml:236): `initialize_execution_context()` — no `initialize_execution_context` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_start__initialize_execution_context(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_start` (workflow.hook.yaml:236): `execute_first_action()` — no `execute_first_action` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_start__execute_first_action(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_start` (workflow.hook.yaml:236): `emit: WorkflowExecutionStartedEvent(id: id, workflow_definition_id: workflow_definition_id, started_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_start__emit_workflow_execution_started_event(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_complete` (workflow.hook.yaml:277): `set: completed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_complete__set_completed_at(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_complete` (workflow.hook.yaml:277): `calculate_execution_summary()` — no `calculate_execution_summary` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_complete__calculate_execution_summary(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_complete` (workflow.hook.yaml:277): `generate_execution_report()` — no `generate_execution_report` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_complete__generate_execution_report(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_complete` (workflow.hook.yaml:277): `notify_workflow_initiator()` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_complete__notify_workflow_initiator(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_execution_complete` (workflow.hook.yaml:277): `emit: WorkflowExecutionCompletedEvent(id: id, status: status, completed_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_execution_complete__emit_workflow_execution_completed_event(&self, _ctx: &WriteCtx, _e: &WorkflowExecution) -> ServiceResult<()> {
        Ok(())
    }

}