CREATE TABLE IF NOT EXISTS document_content (
    document_id uuid PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
    content text NOT NULL DEFAULT '',
    updated_at timestamptz NOT NULL DEFAULT now()
);
