-- The team new cases start with (CN-50). A slot without a row uses Studio's built-in persona.
-- A case copies the template when it is created, so changing it never changes a case.
CREATE TABLE team_template (
    slot TEXT PRIMARY KEY CHECK (slot IN ('intake', 'analysis', 'strategy', 'reviewer')),
    engine TEXT NOT NULL,
    profile TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Workflows saved from a case to start new cases with (CN-21). Steps name team slots, not
-- agents, because every case has its own agents.
CREATE TABLE workflow_templates (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    steps TEXT NOT NULL,
    reviewer TEXT NOT NULL CHECK (reviewer IN ('intake', 'analysis', 'strategy', 'reviewer')),
    created_at TEXT NOT NULL
);
