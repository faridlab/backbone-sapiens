-- Drops the recorded reasons; no session changes state.
-- Stop the new code first: it reads and writes the column. A host whose own SQL uses the type runs its
-- own down migration before this one. Then start the old code.
SET lock_timeout = '5s';
ALTER TABLE sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_end_reason_only_when_ended;
ALTER TABLE sapiens.sessions DROP COLUMN IF EXISTS end_reason;
DO $$
BEGIN
    EXECUTE format('DROP TYPE IF EXISTS %s.session_end_reason', (
        SELECT t.typnamespace::regnamespace
          FROM pg_attribute a JOIN pg_type t ON t.oid = a.atttypid
         WHERE a.attrelid = 'sapiens.sessions'::regclass AND a.attname = 'status'));
END $$;
RESET lock_timeout;
