-- Who may open a document. A document without rows here (everything created
-- before access control existed) is visible to nobody.
CREATE TABLE IF NOT EXISTS document_members (
    document_id uuid NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    user_id uuid NOT NULL,
    email text NOT NULL,
    role text NOT NULL CHECK (role IN ('owner', 'member')),
    added_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (document_id, user_id)
);

CREATE INDEX IF NOT EXISTS ix_document_members_user ON document_members (user_id);
