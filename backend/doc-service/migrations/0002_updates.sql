-- The history of each document as Yjs updates. `document_content` keeps the
-- HTML written before collaboration, which a client imports once.
CREATE TABLE IF NOT EXISTS document_updates (
    seq bigserial PRIMARY KEY,
    document_id uuid NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    data bytea NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_document_updates_document
    ON document_updates (document_id, seq);
