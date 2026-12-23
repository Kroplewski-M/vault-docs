-- Add down migration script here
DROP TABLE IF EXISTS file_chunks;

DROP INDEX IF EXISTS idx_files_pending;

ALTER TABLE files
  DROP COLUMN IF EXISTS indexed_at,
  DROP COLUMN IF EXISTS last_error,
  DROP COLUMN IF EXISTS status;

DROP TYPE IF EXISTS file_status;
