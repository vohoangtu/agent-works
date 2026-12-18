-- Document steps that follow a confirmed requirement. Step states are derived from
-- these two tables, so no step status is stored.
ALTER TABLE runs ADD COLUMN step TEXT;
ALTER TABLE runs ADD COLUMN requirement_version INTEGER;
CREATE INDEX runs_by_step ON runs(case_id, step, ordinal) WHERE step IS NOT NULL;

CREATE TABLE documents (
    ordinal INTEGER PRIMARY KEY,
    case_id BLOB NOT NULL REFERENCES cases(id),
    step TEXT NOT NULL,
    version INTEGER NOT NULL,
    requirement_version INTEGER NOT NULL,
    run_id BLOB NOT NULL UNIQUE REFERENCES runs(id),
    content TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (case_id, step, version)
);
