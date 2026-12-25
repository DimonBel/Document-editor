CREATE TABLE IF NOT EXISTS documents (
    id uuid PRIMARY KEY,
    title text NOT NULL,
    content_ref text,
    version_seq bigint NOT NULL DEFAULT 0,
    created_by uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    is_deleted boolean NOT NULL DEFAULT false,
    deleted_at timestamptz
);

CREATE INDEX IF NOT EXISTS ix_documents_active_created_at
    ON documents (created_at DESC, id DESC)
    WHERE is_deleted = false;
