CREATE TABLE cases (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE agents (
    id BLOB PRIMARY KEY,
    case_id BLOB NOT NULL REFERENCES cases(id),
    slot TEXT NOT NULL CHECK (slot IN ('intake', 'analysis', 'strategy', 'reviewer')),
    version INTEGER NOT NULL,
    UNIQUE (case_id, slot),
    FOREIGN KEY (id, version) REFERENCES persona_versions(agent_id, version)
        DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE persona_versions (
    agent_id BLOB NOT NULL REFERENCES agents(id),
    version INTEGER NOT NULL,
    engine TEXT NOT NULL,
    profile TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (agent_id, version)
);

CREATE TABLE inputs (
    id BLOB PRIMARY KEY,
    case_id BLOB NOT NULL REFERENCES cases(id),
    name TEXT NOT NULL,
    source TEXT,
    size INTEGER,
    created_at TEXT NOT NULL,
    CHECK ((source IS NULL AND size IS NOT NULL) OR (source IS NOT NULL AND size IS NULL))
);
CREATE INDEX inputs_by_case ON inputs(case_id, created_at);

CREATE TABLE runs (
    id BLOB PRIMARY KEY,
    case_id BLOB NOT NULL REFERENCES cases(id),
    agent_id BLOB NOT NULL,
    persona_version INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'running', 'succeeded', 'failed', 'timed_out', 'auth_or_quota', 'needs_login', 'interrupted'
    )),
    exit_code INTEGER,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    FOREIGN KEY (agent_id, persona_version) REFERENCES persona_versions(agent_id, version)
);
CREATE UNIQUE INDEX one_active_run_per_case ON runs(case_id) WHERE status = 'running';

CREATE TABLE workflow_steps (
    case_id BLOB NOT NULL REFERENCES cases(id),
    position INTEGER NOT NULL,
    step TEXT NOT NULL,
    agent_id BLOB REFERENCES agents(id),
    PRIMARY KEY (case_id, position)
);
