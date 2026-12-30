-- Why a session ended.
--
-- Expiry, the idle limit, a replayed token, a sign-out and an operator's act all wrote the same
-- status, so a host could not tell a session that ran out from one that somebody ended.
-- `end_reason` records it. Rows ended before this migration keep NULL: what ended them is not
-- known. A writer that gives no reason leaves NULL too.
--
-- The type is created unqualified, beside the module's other enum types.
--
-- Run it with every old instance stopped: see the changelog. It gives up after five seconds behind a
-- long transaction, so that sign-ins do not queue behind it.

SET lock_timeout = '5s';

DO $$ BEGIN
    CREATE TYPE session_end_reason AS ENUM (
        'rotated', 'expired', 'idle_timeout', 'signed_out', 'signed_out_everywhere',
        'credentials_changed', 'account_disabled', 'replayed', 'ended_by_operator');
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

ALTER TABLE sapiens.sessions ADD COLUMN IF NOT EXISTS end_reason session_end_reason;

-- Only an ended row has a reason.
ALTER TABLE sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_end_reason_only_when_ended;
ALTER TABLE sapiens.sessions ADD CONSTRAINT ck_sessions_end_reason_only_when_ended
    CHECK (end_reason IS NULL OR revoked_at IS NOT NULL);

RESET lock_timeout;
