DROP INDEX one_active_run_per_case;
ALTER TABLE runs RENAME TO old_runs;

CREATE TABLE runs (
    ordinal INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    case_id BLOB NOT NULL REFERENCES cases(id),
    agent_id BLOB NOT NULL,
    persona_version INTEGER NOT NULL,
    request TEXT,
    request_key TEXT,
    resumed_from BLOB REFERENCES runs(id),
    status TEXT NOT NULL CHECK (status IN (
        'queued', 'running', 'cancel_requested', 'succeeded', 'failed',
        'timed_out', 'auth_or_quota', 'quota_exhausted', 'needs_login', 'interrupted', 'cancelled'
    )),
    exit_code INTEGER,
    queued_at TEXT NOT NULL,
    started_at TEXT,
    finished_at TEXT,
    server_id BLOB,
    process_pid INTEGER,
    process_start TEXT,
    process_boot BLOB,
    UNIQUE (case_id, request_key),
    FOREIGN KEY (agent_id, persona_version) REFERENCES persona_versions(agent_id, version)
);

INSERT INTO runs (id, case_id, agent_id, persona_version, status, exit_code, queued_at, started_at, finished_at)
SELECT id, case_id, agent_id, persona_version, status, exit_code, started_at, started_at, finished_at
FROM old_runs ORDER BY started_at, id;

DROP TABLE old_runs;
CREATE UNIQUE INDEX one_active_run_per_case ON runs(case_id)
    WHERE status IN ('running', 'cancel_requested');
CREATE INDEX queued_runs_by_case ON runs(case_id, ordinal) WHERE status = 'queued';

CREATE TABLE run_logs (
    run_id BLOB NOT NULL REFERENCES runs(id),
    seq INTEGER NOT NULL,
    stream TEXT NOT NULL CHECK (stream IN ('stdout', 'stderr', 'studio')),
    text TEXT NOT NULL,
    PRIMARY KEY (run_id, seq)
) WITHOUT ROWID;
