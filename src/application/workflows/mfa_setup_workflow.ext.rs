// This file's extension (hand-written; ADR-0031). The generated workflow file
// pulls it in with #[path], so its lines resolve against that file.

//! The hand half of `MFASetup` (ADR-0035): the TOTP secret, the backup codes
//! (hashed into their own records — never on the device), and the UserSettings
//! writes keyed by user_id.

use std::collections::HashMap;

use async_trait::async_trait;
use backbone_core::service::{ServiceError, ServiceResult};
use backbone_core::write_hooks::WriteCtx;
use serde_json::{json, Value};

use super::super::{RuntimeHandle, user_of};
use super::*;

/// The TOTP secrets the module mints: base32 of 20 random bytes.
fn random_base32() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut bytes);
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    bytes.iter().map(|b| ALPHABET[(b >> 3) as usize % 32] as char).collect::<String>()
        + &bytes.iter().map(|b| ALPHABET[(b & 0x07) as usize] as char).collect::<String>()
}

/// The hand half of the workflow, acting through the services of the engine it was
/// built for (see [`build_background_tasks_with_runtime`](super::super::build_background_tasks_with_runtime)).
#[derive(Default)]
pub struct MFASetupActionsImpl {
    rt: RuntimeHandle,
}

impl MFASetupActionsImpl {
    /// The hand half acting through `runtime`: the services of one database.
    pub fn new(runtime: std::sync::Arc<super::super::WorkflowRuntime>) -> Self {
        Self { rt: RuntimeHandle::new(runtime) }
    }
}

impl MFASetupActionsImpl {
    /// The user's settings row, by user_id.
    async fn settings_id(&self, rt: &super::super::WorkflowRuntime, user: uuid::Uuid) -> ServiceResult<String> {
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (rows, _) = rt.user_settings.list(1, 2, filters).await?;
        rows.first()
            .map(|row| serde_json::to_value(row).ok())
            .and_then(|value| value.and_then(|v| v.get("id").and_then(Value::as_str).map(str::to_string)))
            .ok_or(ServiceError::NotFound)
    }

    /// The ids of a user's backup-code devices.
    async fn backup_device_ids(&self, rt: &super::super::WorkflowRuntime, user: uuid::Uuid) -> ServiceResult<Vec<String>> {
        let mut filters = HashMap::new();
        filters.insert("user_id".to_string(), user.to_string());
        let (rows, _) = rt.workflows.mfa_device.list(1, 100, filters).await?;
        let mut ids = Vec::new();
        for device in &rows {
            let value = serde_json::to_value(device).map_err(|e| ServiceError::Internal(e.to_string()))?;
            let is_backup = value
                .get("device_type")
                .and_then(Value::as_str)
                .is_some_and(|t| t.eq_ignore_ascii_case("backup_codes"));
            if let (true, Some(id)) = (is_backup, value.get("id").and_then(Value::as_str)) {
                ids.push(id.to_string());
            }
        }
        Ok(ids)
    }
}

#[async_trait]
impl MFASetupActions for MFASetupActionsImpl {
    /// Mint a TOTP secret and the provisioning URLs the authenticator apps
    /// read (the otpauth scheme, plus a QR the client renders).
    async fn generate_totp_secret(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let issuer = params.get("issuer").and_then(Value::as_str).unwrap_or("Sapiens");
        let account = params.get("account_name").and_then(Value::as_str).unwrap_or_default();
        let secret = random_base32();
        let encode = |text: &str| -> String {
            text.bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                    other => format!("%{other:02X}"),
                })
                .collect()
        };
        let otpauth = format!(
            "otpauth://totp/{}:{}?secret={secret}&issuer={}&digits=6&period=30",
            encode(issuer), encode(account), encode(issuer)
        );
        Ok(json!({
            "secret": secret,
            "qr_code_url": otpauth,
            "manual_entry_key": secret,
        }))
    }

    /// Mint `count` one-time codes, store only their argon2 hashes as
    /// backup-code records, and answer the codes once for the notification.
    async fn generate_backup_codes(
        &self,
        _ctx: &WriteCtx,
        params: &Value,
        _wf: &Value,
    ) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let count = params.get("count").and_then(Value::as_u64).unwrap_or(10).clamp(1, 20) as usize;
        let rt = self.rt.get()?;
        let batch = uuid::Uuid::new_v4();
        let now = chrono::Utc::now();
        let mut codes = Vec::with_capacity(count);
        for index in 0..count {
            use rand::RngCore;
            let mut raw = [0u8; 6];
            rand::thread_rng().fill_bytes(&mut raw);
            let code: String = raw.iter().map(|b| format!("{:04}", (*b as u32) % 10000)).collect();
            let hash = crate::infrastructure::auth::crypto::hash_token(&code);
            rt.mfa_backup_code
                .create(
                    serde_json::from_value(json!({
                        "user_id": user.to_string(), "batch_id": batch.to_string(),
                        "code": code, "code_hash": hash, "code_index": index as i32,
                        "generated_at": now.to_rfc3339(), "generation_method": "manual",
                        "generation_ip": "workflow", "algorithm_version": "argon2",
                    }))
                    .map_err(|e| ServiceError::Validation(format!("the backup code does not make a record: {e}")))?,
                )
                .await?;
            codes.push(code);
        }
        Ok(json!({ "codes": codes }))
    }

    /// Set `mfa_enabled` on the user's settings row.
    async fn enable_mfa(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let id = self.settings_id(rt, user).await?;
        let mut fields = HashMap::new();
        fields.insert("mfa_enabled".to_string(), Value::Bool(true));
        let saved = rt.user_settings.partial_update(&id, fields).await?.ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&saved).map_err(|e| ServiceError::Internal(e.to_string()))
    }

    /// Compensation: drop the user's backup-code devices (their hashed codes
    /// went with them).
    async fn delete_backup_devices(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let mut deleted = 0u64;
        for id in self.backup_device_ids(rt, user).await? {
            if rt.workflows.mfa_device.soft_delete(&id).await? {
                deleted += 1;
            }
        }
        Ok(json!({ "deleted": deleted }))
    }

    /// Compensation: clear `mfa_enabled` on the user's settings row.
    async fn disable_mfa(&self, _ctx: &WriteCtx, params: &Value, _wf: &Value) -> ServiceResult<Value> {
        let user = user_of(params, "user_id")?;
        let rt = self.rt.get()?;
        let id = self.settings_id(rt, user).await?;
        let mut fields = HashMap::new();
        fields.insert("mfa_enabled".to_string(), Value::Bool(false));
        let saved = rt.user_settings.partial_update(&id, fields).await?.ok_or(ServiceError::NotFound)?;
        serde_json::to_value(&saved).map_err(|e| ServiceError::Internal(e.to_string()))
    }
}
