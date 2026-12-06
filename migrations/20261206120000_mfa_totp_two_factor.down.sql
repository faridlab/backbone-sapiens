-- Down: put the two-factor tables back in their earlier shape.
--
-- What the up step removed for safety does not come back: plain-text backup
-- codes and plain-text seeds are gone for good, and retired devices stay
-- retired. Rows the earlier shape cannot hold are removed: enrolment
-- challenges (no device) and argon2id-hashed backup codes (longer than the old
-- 64-character bound, and unverifiable by the earlier code anyway).

-- ── mfa_sessions ─────────────────────────────────────────────────────────────

DELETE FROM sapiens.mfa_sessions WHERE device_id IS NULL;
ALTER TABLE sapiens.mfa_sessions ALTER COLUMN device_id SET NOT NULL;
ALTER TABLE sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_id_required__required;
ALTER TABLE sapiens.mfa_sessions
    ADD CONSTRAINT ck_mfa_sessions_device_id_required__required CHECK ((device_id IS NOT NULL AND btrim(device_id::text) <> ''));
ALTER TABLE sapiens.mfa_sessions DROP COLUMN IF EXISTS remember_me;
ALTER TABLE sapiens.mfa_sessions DROP COLUMN IF EXISTS challenge_purpose;
DROP TYPE IF EXISTS mfa_challenge_purpose;

-- ── mfa_backup_codes ─────────────────────────────────────────────────────────

DELETE FROM sapiens.mfa_backup_codes WHERE char_length(code_hash) > 64;
ALTER TABLE sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_hash_max_length__max_length;
ALTER TABLE sapiens.mfa_backup_codes
    ADD CONSTRAINT ck_mfa_backup_codes_code_hash_max_length__max_length CHECK ((char_length(code_hash) <= 64));

-- The plain-text column returns holding a placeholder, and every remaining
-- code is revoked: none can be shown or checked in the earlier shape.
ALTER TABLE sapiens.mfa_backup_codes ADD COLUMN IF NOT EXISTS code TEXT;
UPDATE sapiens.mfa_backup_codes SET code = 'REVOKED' WHERE code IS NULL;
UPDATE sapiens.mfa_backup_codes
   SET is_revoked = TRUE, revoked_at = now(), revocation_reason = 'two-factor schema rolled back'
 WHERE is_revoked = FALSE;
ALTER TABLE sapiens.mfa_backup_codes ALTER COLUMN code SET NOT NULL;
ALTER TABLE sapiens.mfa_backup_codes
    ADD CONSTRAINT ck_mfa_backup_codes_code_required__required CHECK ((code IS NOT NULL AND btrim(code::text) <> ''));
ALTER TABLE sapiens.mfa_backup_codes
    ADD CONSTRAINT ck_mfa_backup_codes_code_max_length__max_length CHECK ((char_length(code) <= 10));

-- ── mfa_devices ──────────────────────────────────────────────────────────────

DROP INDEX IF EXISTS sapiens.uq_mfa_devices_one_confirmed_totp;
ALTER TABLE sapiens.mfa_devices DROP COLUMN IF EXISTS totp_last_used_step;
