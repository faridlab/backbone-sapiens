-- Why a session ended.
--
-- Expiry, the idle limit, a replayed token, a sign-out and an operator's act all wrote the same
-- status, so a host could not tell a session that ran out from one that somebody ended.
-- `end_reason` records it. Rows ended before this migration keep NULL: what ended them is not
-- known. A writer that gives no reason leaves NULL too.
--
-- The type is created in the schema of the module's other enum types, found through the status of the
-- same table. Unqualified it would follow the search path of whoever runs this, and a database user
-- with a schema of its own name puts that one first: the application would not find the type.
--
-- Run it with every old instance stopped: see the changelog. It gives up after five seconds behind a
-- long transaction, so that sign-ins do not queue behind it.

SET lock_timeout = '5s';

DO $$
DECLARE
    beside regnamespace := (
        SELECT t.typnamespace::regnamespace
          FROM pg_attribute a JOIN pg_type t ON t.oid = a.atttypid
         WHERE a.attrelid = 'sapiens.sessions'::regclass AND a.attname = 'status');
BEGIN
    BEGIN
        EXECUTE format('CREATE TYPE %s.session_end_reason AS ENUM (
            ''rotated'', ''expired'', ''idle_timeout'', ''signed_out'', ''signed_out_everywhere'',
            ''credentials_changed'', ''account_disabled'', ''replayed'', ''ended_by_operator'')', beside);
    EXCEPTION WHEN duplicate_object THEN NULL;
    END;
    EXECUTE format('ALTER TABLE sapiens.sessions ADD COLUMN IF NOT EXISTS end_reason %s.session_end_reason',
                   beside);
END $$;

-- Only an ended row has a reason.
ALTER TABLE sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_end_reason_only_when_ended;
ALTER TABLE sapiens.sessions ADD CONSTRAINT ck_sessions_end_reason_only_when_ended
    CHECK (end_reason IS NULL OR revoked_at IS NOT NULL);

RESET lock_timeout;
