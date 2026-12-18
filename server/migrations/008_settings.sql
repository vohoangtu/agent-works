-- What the owner sets for each document step (CN-20, CN-26): a name of their own, the earlier
-- steps whose documents it reads (a JSON list of step names; NULL reads every earlier step) and
-- how often the reviewer's no is fixed before the owner is asked (NULL uses Studio's default).
ALTER TABLE workflow_steps ADD COLUMN title TEXT;
ALTER TABLE workflow_steps ADD COLUMN inputs TEXT;
ALTER TABLE workflow_steps ADD COLUMN max_fixes INTEGER CHECK (max_fixes BETWEEN 0 AND 5);

-- Settings the owner changes in Studio (CN-52, CN-53): the password hash, the agent-ctl path
-- and the time limit of a run. A missing key uses the value Studio started with.
CREATE TABLE settings (
    key TEXT PRIMARY KEY CHECK (key IN ('password', 'agent_ctl', 'timeout_seconds')),
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Signed-in browsers (CN-52). Only a SHA-256 of each session key is kept.
CREATE TABLE sessions (
    key_hash BLOB PRIMARY KEY,
    created_at TEXT NOT NULL
);
