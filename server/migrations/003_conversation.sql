CREATE TABLE messages (
    ordinal INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    case_id BLOB NOT NULL REFERENCES cases(id),
    sender TEXT NOT NULL CHECK (sender IN ('owner', 'intake')),
    text TEXT NOT NULL,
    attachments TEXT NOT NULL,
    request_key TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (case_id, request_key)
);
CREATE INDEX messages_by_case ON messages(case_id, ordinal);

CREATE TABLE requirement_versions (
    case_id BLOB NOT NULL REFERENCES cases(id),
    version INTEGER NOT NULL,
    author TEXT NOT NULL CHECK (author IN ('owner', 'intake')),
    content TEXT NOT NULL,
    created_at TEXT NOT NULL,
    confirmed_at TEXT,
    PRIMARY KEY (case_id, version)
) WITHOUT ROWID;

ALTER TABLE runs ADD COLUMN message_id BLOB REFERENCES messages(id);
ALTER TABLE runs ADD COLUMN problem TEXT;
CREATE INDEX runs_by_message ON runs(message_id, ordinal) WHERE message_id IS NOT NULL;
