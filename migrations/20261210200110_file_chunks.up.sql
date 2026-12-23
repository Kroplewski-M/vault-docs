-- Add up migration script here
CREATE TYPE file_status AS ENUM ('pending', 'indexing', 'indexed', 'failed');

ALTER TABLE files
  ADD COLUMN status        file_status NOT NULL DEFAULT 'pending',
  ADD COLUMN last_error    TEXT,
  ADD COLUMN indexed_at    TIMESTAMPTZ;

CREATE INDEX idx_files_pending ON files (created_at) WHERE status IN ('pending', 'indexing');

CREATE TABLE file_chunks (
  id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  file_id      UUID NOT NULL REFERENCES files(id) ON DELETE CASCADE,
  chunk_index  INT  NOT NULL,
  content_enc  BYTEA NOT NULL,
  nonce        BYTEA NOT NULL,
  embedding    vector(1024) NOT NULL,  
  UNIQUE (file_id, chunk_index)
);
CREATE INDEX ON file_chunks USING hnsw (embedding vector_cosine_ops);
