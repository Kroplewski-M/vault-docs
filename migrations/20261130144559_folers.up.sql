-- Add up migration script here
CREATE TABLE folders
(
  id UUID PRIMARY KEY DEFAULT uuidv7(),
  name VARCHAR(200) NOT NULL,
  user_id UUID NOT NULL REFERENCES users(id),
  created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
  folder_id UUID NULL REFERENCES folders(id),

  CONSTRAINT chk_folders_not_own_parent CHECK (folder_id IS NULL OR folder_id <> id),
  CONSTRAINT uq_folders_id_user UNIQUE (id, user_id)
);
CREATE UNIQUE INDEX uq_folders_user_parent_name ON folders (user_id, folder_id, lower(name)) NULLS NOT DISTINCT;

CREATE INDEX idx_folders_user_id ON folders (user_id);
CREATE INDEX idx_folders_folder_id ON folders (folder_id);

ALTER TABLE files 
ADD folder_id UUID NULL REFERENCES folders(id);

CREATE INDEX idx_files_folder_id ON files(folder_id);
