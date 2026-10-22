//! The hand-written half of the triggers of `DataExport` (ADR-0031/0034): what
//! the schema's `triggers:` cannot say. The generated write hooks call these
//! methods in file order, inside the write's transaction; an error rolls the
//! write back with everything it staged.
//!
//! These were declarations nothing performed while the module ran
//! `legacy_triggers: true`. Where the module's hand code held the real behaviour, it is ported here; where it never existed, the method says so and does nothing.

use super::*;

/// The implementation the generated service builder attaches.
#[derive(Default)]
pub struct DataExportTriggersImpl;

#[async_trait]
impl DataExportTriggers for DataExportTriggersImpl {
    /// `after_create` (data_export.hook.yaml:178): `emit: DataExportRequestedEvent(user_id: user_id, requested_by: requested_by, format: format, includes: includes)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__emit_data_export_requested_event(&self, _ctx: &WriteCtx, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_create` (data_export.hook.yaml:178): `enqueue: process_data_export(id)` — no scheduler or queue is wired in the module, and nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_create__enqueue_process_data_export(&self, _ctx: &WriteCtx, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_complete` (data_export.hook.yaml:189): `generate_export_file()` — no `generate_export_file` exists anywhere in the module's hand code (a name the declaration invented); nothing ran it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_complete__generate_export_file(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_complete` (data_export.hook.yaml:189): `send_email(data_export_ready, user.email, { download_url: file_url, expires_at: expires_at, format: format })` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_complete__send_email_data_export_ready(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `after_fail` (data_export.hook.yaml:194): `send_email(data_export_failed, user.email, { error_message: error_message })` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn after_fail__send_email_data_export_failed(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `scheduled_cleanup` (data_export.hook.yaml:198): `trigger: delete_expired_exports; trigger: delete_old_failed_exports` — neither `delete_expired_exports`, `delete_old_failed_exports` exists anywhere in the module's hand code (names the declaration invented); nothing ran them under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn scheduled__scheduled_cleanup(&self, _ctx: &WriteCtx) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter pending` (data_export.hook.yaml:15): `emit: DataExportRequestedEvent(user_id: user_id, requested_by: requested_by, format: format, includes: includes)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_pending__emit_data_export_requested_event(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter processing` (data_export.hook.yaml:21): `set: status = processing` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_processing__set_status(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter completed` (data_export.hook.yaml:26): `set: completed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_completed__set_completed_at(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter completed` (data_export.hook.yaml:26): `set: file_url = generate_export_file_url()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_completed__set_file_url(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter completed` (data_export.hook.yaml:26): `send_email(data_export_ready, user.email, { download_url: file_url, expires_at: expires_at })` — the module wires no mail transport (the notification delivery seam of ADR-0034 has no implementer yet), and nothing sent it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_completed__send_email_data_export_ready(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter failed` (data_export.hook.yaml:34): `set: completed_at = now()` — an after-write `set:` would need a second write of the row, and nothing stamped it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_failed__set_completed_at(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

    /// `on_enter failed` (data_export.hook.yaml:34): `emit: DataExportFailedEvent(user_id: user_id, export_id: id, error: error_message)` — the emit's arguments name the request or a relation, which the row cannot know; nothing staged it under the legacy flag. Kept as the declaration's no-op.
    #[allow(unused_variables)]
    async fn on_enter_failed__emit_data_export_failed_event(&self, _ctx: &WriteCtx, _old: &DataExport, _e: &DataExport) -> ServiceResult<()> {
        Ok(())
    }

}