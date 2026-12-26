-- The document service's own schema. Earlier versions kept these tables in
-- `public`, shared with other services; move them here with their data.
ALTER TABLE IF EXISTS public.documents SET SCHEMA documents;
ALTER TABLE IF EXISTS public.document_content SET SCHEMA documents;
ALTER TABLE IF EXISTS public.document_members SET SCHEMA documents;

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

CREATE TABLE IF NOT EXISTS document_content (
    document_id uuid PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
    content text NOT NULL DEFAULT '',
    updated_at timestamptz NOT NULL DEFAULT now()
);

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

CREATE TABLE IF NOT EXISTS outbox_messages (
    id              uuid PRIMARY KEY,
    occurred_at     timestamptz NOT NULL DEFAULT now(),
    topic           varchar(128) NOT NULL,
    aggregate_type  varchar(128) NOT NULL,
    aggregate_id    varchar(128) NOT NULL,
    correlation_id  varchar(64)  NOT NULL,
    payload         jsonb        NOT NULL,
    status          smallint     NOT NULL DEFAULT 0,
    attempt_count   integer      NOT NULL DEFAULT 0,
    last_error      varchar(2048),
    next_attempt_at timestamptz  NOT NULL DEFAULT now(),
    lease_until     timestamptz,
    leased_to       varchar(128),
    sent_at         timestamptz,
    created_at      timestamptz  NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS ix_outbox_messages_pending
    ON outbox_messages (next_attempt_at) WHERE status IN (0, 1);
CREATE INDEX IF NOT EXISTS ix_outbox_messages_sent
    ON outbox_messages (sent_at) WHERE status = 3;
CREATE INDEX IF NOT EXISTS ix_outbox_messages_lease_reap
    ON outbox_messages (lease_until) WHERE status = 2;
