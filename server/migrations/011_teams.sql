-- Teams other than Advisory (CN-57). A case keeps the team it was created with; each team has
-- its own roles, so slots are no longer one fixed list and Studio checks them in code. Studio
-- runs this migration with foreign keys off and checks them before it commits.
ALTER TABLE cases ADD COLUMN team TEXT NOT NULL DEFAULT 'tu-van';

CREATE TABLE new_agents (
    id BLOB PRIMARY KEY,
    case_id BLOB NOT NULL REFERENCES cases(id),
    slot TEXT NOT NULL,
    version INTEGER NOT NULL,
    UNIQUE (case_id, slot),
    FOREIGN KEY (id, version) REFERENCES persona_versions(agent_id, version)
        DEFERRABLE INITIALLY DEFERRED
);
INSERT INTO new_agents (rowid, id, case_id, slot, version)
    SELECT rowid, id, case_id, slot, version FROM agents;
DROP TABLE agents;
ALTER TABLE new_agents RENAME TO agents;

-- The team template now has one row per team and slot.
CREATE TABLE new_team_template (
    team TEXT NOT NULL,
    slot TEXT NOT NULL,
    engine TEXT NOT NULL,
    profile TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    model TEXT,
    PRIMARY KEY (team, slot)
);
INSERT INTO new_team_template (team, slot, engine, profile, updated_at, model)
SELECT 'tu-van', slot, engine, profile, updated_at, model FROM team_template;
DROP TABLE team_template;
ALTER TABLE new_team_template RENAME TO team_template;

CREATE TABLE new_template_lessons (
    id BLOB PRIMARY KEY,
    team TEXT NOT NULL,
    slot TEXT NOT NULL,
    text TEXT NOT NULL,
    -- The case lesson it was copied from, while that still exists.
    source BLOB,
    created_at TEXT NOT NULL
);
INSERT INTO new_template_lessons (id, team, slot, text, source, created_at)
SELECT id, 'tu-van', slot, text, source, created_at FROM template_lessons;
DROP TABLE template_lessons;
ALTER TABLE new_template_lessons RENAME TO template_lessons;
CREATE INDEX template_lessons_by_slot ON template_lessons(team, slot, created_at);

-- A saved workflow starts cases of the team it was saved from.
CREATE TABLE new_workflow_templates (
    id BLOB PRIMARY KEY,
    team TEXT NOT NULL,
    name TEXT NOT NULL UNIQUE,
    steps TEXT NOT NULL,
    reviewer TEXT NOT NULL,
    created_at TEXT NOT NULL
);
INSERT INTO new_workflow_templates (id, team, name, steps, reviewer, created_at)
SELECT id, 'tu-van', name, steps, reviewer, created_at FROM workflow_templates;
DROP TABLE workflow_templates;
ALTER TABLE new_workflow_templates RENAME TO workflow_templates;
