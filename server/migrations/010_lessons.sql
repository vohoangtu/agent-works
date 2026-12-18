-- Lessons an agent draws from documents the owner accepted (CN-51). Only approved ones reach
-- that agent's runs, as part of its persona snapshot. Kept here, not in the workspace, because
-- agents can write to the workspace but never read the database.
CREATE TABLE lessons (
    id BLOB PRIMARY KEY,
    case_id BLOB NOT NULL REFERENCES cases(id),
    agent_id BLOB NOT NULL REFERENCES agents(id),
    -- The run that proposed it; none for a lesson copied from the team template.
    run_id BLOB REFERENCES runs(id),
    text TEXT NOT NULL,
    reason TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('proposed', 'approved', 'rejected', 'revoked')),
    created_at TEXT NOT NULL,
    decided_at TEXT
);
CREATE INDEX lessons_by_agent ON lessons(agent_id, status);
CREATE INDEX lessons_by_case ON lessons(case_id, created_at);

-- Approved lessons the owner wants every new case's agent of a slot to start with. A case
-- copies them when it is created, like the rest of the team template.
CREATE TABLE template_lessons (
    id BLOB PRIMARY KEY,
    slot TEXT NOT NULL CHECK (slot IN ('intake', 'analysis', 'strategy', 'reviewer')),
    text TEXT NOT NULL,
    -- The case lesson it was copied from, while that still exists.
    source BLOB,
    created_at TEXT NOT NULL
);
CREATE INDEX template_lessons_by_slot ON template_lessons(slot, created_at);

-- A run that asks an agent for lessons, rather than a chat reply or a workflow step.
ALTER TABLE runs ADD COLUMN lessons INTEGER NOT NULL DEFAULT 0;
