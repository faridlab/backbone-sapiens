-- Drops the recorded reasons; no session changes state.
-- Start the old code first: the new code reads and writes the column.
SET lock_timeout = '5s';
ALTER TABLE sapiens.sessions DROP CONSTRAINT IF EXISTS ck_sessions_end_reason_only_when_ended;
ALTER TABLE sapiens.sessions DROP COLUMN IF EXISTS end_reason;
DROP TYPE IF EXISTS session_end_reason;
RESET lock_timeout;
