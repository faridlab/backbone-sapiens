//! The hand-written half of the triggers of `AnalyticsReport` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct AnalyticsReportTriggersImpl;

#[async_trait]
impl AnalyticsReportTriggers for AnalyticsReportTriggersImpl {
    /// `after_report_generate` (analytics.hook.yaml:146): `compile_report_data(start_date, end_date, filters)` — no `compile_report_data` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_report_generate__compile_report_data(&self, _ctx: &WriteCtx, _e: &AnalyticsReport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_report_generate` (analytics.hook.yaml:146): `calculate_report_statistics()` — no `calculate_report_statistics` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_report_generate__calculate_report_statistics(&self, _ctx: &WriteCtx, _e: &AnalyticsReport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_report_generate` (analytics.hook.yaml:146): `generate_report_charts()` — no `generate_report_charts` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_report_generate__generate_report_charts(&self, _ctx: &WriteCtx, _e: &AnalyticsReport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_report_generate` (analytics.hook.yaml:146): `notify_subscribers(report_url)` — the module wires no notification delivery, and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_report_generate__notify_subscribers(&self, _ctx: &WriteCtx, _e: &AnalyticsReport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_report_generate` (analytics.hook.yaml:146): `emit: AnalyticsReportGeneratedEvent(id: id, report_type: report_type, generated_at: now() })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_report_generate__emit_analytics_report_generated_event(&self, _ctx: &WriteCtx, _e: &AnalyticsReport) -> ServiceResult<()> {
        Ok(())
    }

}