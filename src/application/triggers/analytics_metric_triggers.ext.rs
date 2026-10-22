//! The hand-written half of the triggers of `AnalyticsMetric` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct AnalyticsMetricTriggersImpl;

#[async_trait]
impl AnalyticsMetricTriggers for AnalyticsMetricTriggersImpl {
    /// `after_metric_update` (analytics.hook.yaml:137): `calculate_aggregations(metric_name, time_window)` — no `calculate_aggregations` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_metric_update__calculate_aggregations(&self, _ctx: &WriteCtx, _e: &AnalyticsMetric) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_metric_update` (analytics.hook.yaml:137): `update_dashboard_data(metric_name, new_value)` — no `update_dashboard_data` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_metric_update__update_dashboard_data(&self, _ctx: &WriteCtx, _e: &AnalyticsMetric) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_metric_update` (analytics.hook.yaml:137): `check_thresholds(metric_name, new_value)` — no `check_thresholds` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_metric_update__check_thresholds(&self, _ctx: &WriteCtx, _e: &AnalyticsMetric) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_metric_update` (analytics.hook.yaml:137): `emit: AnalyticsMetricUpdatedEvent(id: id, metric_name: metric_name, value: value })` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_metric_update__emit_analytics_metric_updated_event(&self, _ctx: &WriteCtx, _e: &AnalyticsMetric) -> ServiceResult<()> {
        Ok(())
    }

}