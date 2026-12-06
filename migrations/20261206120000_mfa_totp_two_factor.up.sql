-- Two-factor sign-in (TOTP): the columns, constraints and clean-up it needs.
--
-- Hand-written. Earlier releases stored the parts of two-factor without the
-- code that uses them, and stored some of them unsafely: backup codes in plain
-- text beside an unsalted SHA-256, and a TOTP seed column described as
-- encrypted that nothing encrypted. This migration removes what was stored
-- unsafely and adds what code checking and the sign-in challenge need.

-- ── mfa_devices ──────────────────────────────────────────────────────────────

-- The last RFC 6238 time step a device accepted a code for: a code is accepted
-- only for a later step, so a code once used cannot be used again.
ALTER TABLE sapiens.mfa_devices ADD COLUMN IF NOT EXISTS totp_last_used_step BIGINT;

-- No plain-text seed stays behind. The module seals a seed into `secret`
-- (`<key id>:<base64>`); nothing ever wrote a usable `totp_secret`.
UPDATE sapiens.mfa_devices SET totp_secret = NULL WHERE totp_secret IS NOT NULL;

-- A TOTP device whose secret is not a sealed seed can never verify a code: it
-- was written before the module checked codes. It is retired, so its user is
-- not taken for enrolled and locked out of sign-in, and it gives up its name
-- (the per-user name index covers retired rows too) so enrolment can reuse it.
UPDATE sapiens.mfa_devices
   SET status = CASE WHEN status = 'active' THEN 'inactive'::mfa_device_status ELSE status END,
       device_name = left(coalesce(device_name, 'device'), 80) || ' (retired ' || left(id::text, 8) || ')',
       metadata = jsonb_set(metadata, '{deleted_at}', to_jsonb(now()))
 WHERE device_type = 'totp'
   AND (metadata->>'deleted_at') IS NULL
   AND (secret IS NULL OR secret !~ '^k[0-9]+:');

-- One confirmed TOTP device per user, held by the database (the
-- `single_active_totp` rule of mfa_device.hook.yaml). Skipped with a notice
-- where stored rows break it.
DO $$
BEGIN
    IF to_regclass('sapiens.uq_mfa_devices_one_confirmed_totp') IS NULL THEN
        IF EXISTS (
            SELECT 1 FROM sapiens.mfa_devices
             WHERE device_type = 'totp' AND status = 'active' AND verified_at IS NOT NULL
               AND (metadata->>'deleted_at') IS NULL
             GROUP BY user_id HAVING count(*) > 1
        ) THEN
            RAISE NOTICE 'uq_mfa_devices_one_confirmed_totp not added: some users hold several confirmed TOTP devices';
        ELSE
            CREATE UNIQUE INDEX uq_mfa_devices_one_confirmed_totp ON sapiens.mfa_devices (user_id)
             WHERE device_type = 'totp' AND status = 'active' AND verified_at IS NOT NULL
               AND (metadata->>'deleted_at') IS NULL;
        END IF;
    END IF;
END $$;

-- ── mfa_backup_codes ─────────────────────────────────────────────────────────

-- Codes of earlier releases were stored in plain text with an unsalted hash:
-- they are revoked, and the plain-text column is dropped with them.
UPDATE sapiens.mfa_backup_codes
   SET is_revoked = TRUE, revoked_at = now(), revocation_reason = 'stored without a salted hash'
 WHERE algorithm_version IS DISTINCT FROM 'argon2id-v1' AND is_revoked = FALSE;

ALTER TABLE sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_required__required;
ALTER TABLE sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_max_length__max_length;
ALTER TABLE sapiens.mfa_backup_codes DROP COLUMN IF EXISTS code;

-- An argon2id hash in PHC form (`$argon2id$v=19$m=…$<salt>$<hash>`) is about a
-- hundred characters; the old bound was a SHA-256 hex digest's 64.
ALTER TABLE sapiens.mfa_backup_codes DROP CONSTRAINT IF EXISTS ck_mfa_backup_codes_code_hash_max_length__max_length;
ALTER TABLE sapiens.mfa_backup_codes
    ADD CONSTRAINT ck_mfa_backup_codes_code_hash_max_length__max_length CHECK ((char_length(code_hash) <= 255));

-- ── mfa_sessions ─────────────────────────────────────────────────────────────

-- What a sign-in challenge completes: the second step of an enrolled user, or
-- the enrolment a host's policy requires before sign-in.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'mfa_challenge_purpose') THEN
        CREATE TYPE mfa_challenge_purpose AS ENUM ('sign_in', 'enrolment');
    END IF;
END $$;

ALTER TABLE sapiens.mfa_sessions
    ADD COLUMN IF NOT EXISTS challenge_purpose mfa_challenge_purpose NOT NULL DEFAULT 'sign_in';
ALTER TABLE sapiens.mfa_sessions ADD COLUMN IF NOT EXISTS remember_me BOOLEAN NOT NULL DEFAULT FALSE;

-- An enrolment challenge has no device yet.
ALTER TABLE sapiens.mfa_sessions DROP CONSTRAINT IF EXISTS ck_mfa_sessions_device_id_required__required;
ALTER TABLE sapiens.mfa_sessions ALTER COLUMN device_id DROP NOT NULL;

-- ── user_settings ────────────────────────────────────────────────────────────

-- `mfa_enabled` mirrors whether a confirmed authenticator exists.
UPDATE sapiens.user_settings us SET mfa_enabled = FALSE
 WHERE us.mfa_enabled
   AND NOT EXISTS (
       SELECT 1 FROM sapiens.mfa_devices d
        WHERE d.user_id = us.user_id AND d.device_type = 'totp' AND d.status = 'active'
          AND d.verified_at IS NOT NULL AND (d.metadata->>'deleted_at') IS NULL
   );
