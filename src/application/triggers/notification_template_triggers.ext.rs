//! The hand-written half of the triggers of `NotificationTemplate` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct NotificationTemplateTriggersImpl;

#[async_trait]
impl NotificationTemplateTriggers for NotificationTemplateTriggersImpl {
    /// `after_template_create` (notification.hook.yaml:178): `validate_template_syntax(content)` — no `validate_template_syntax` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_template_create__validate_template_syntax(&self, _ctx: &WriteCtx, _e: &NotificationTemplate) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_template_create` (notification.hook.yaml:178): `extract_placeholders(content)` — no `extract_placeholders` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_template_create__extract_placeholders(&self, _ctx: &WriteCtx, _e: &NotificationTemplate) -> ServiceResult<()> {
        Ok(())
    }

}