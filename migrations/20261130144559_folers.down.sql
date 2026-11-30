-- Add down migration script here
ALTER TABLE files DROP COLUMN IF EXISTS folder_id;

DROP TABLE IF EXISTS folders;
