//! The hand-written half of the triggers of `WorkflowDefinition` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct WorkflowDefinitionTriggersImpl;

#[async_trait]
impl WorkflowDefinitionTriggers for WorkflowDefinitionTriggersImpl {
    /// `after_workflow_definition_create` (workflow.hook.yaml:217): `validate_workflow_structure()` — no `validate_workflow_structure` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_definition_create__validate_workflow_structure(&self, _ctx: &WriteCtx, _e: &WorkflowDefinition) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_definition_create` (workflow.hook.yaml:217): `compile_workflow_actions()` — no `compile_workflow_actions` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_definition_create__compile_workflow_actions(&self, _ctx: &WriteCtx, _e: &WorkflowDefinition) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_definition_create` (workflow.hook.yaml:217): `setup_triggers_if_needed()` — no `setup_triggers_if_needed` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_definition_create__setup_triggers_if_needed(&self, _ctx: &WriteCtx, _e: &WorkflowDefinition) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_workflow_definition_create` (workflow.hook.yaml:217): `emit: WorkflowDefinitionCreatedEvent(id: id, workflow_type: workflow_type, trigger_type: trigger_type })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_workflow_definition_create__emit_workflow_definition_created_event(&self, _ctx: &WriteCtx, _e: &WorkflowDefinition) -> ServiceResult<()> {
        Ok(())
    }

}