-- An archived case leaves the main list but keeps working when opened.
ALTER TABLE cases ADD COLUMN archived_at TEXT;

-- What the owner set for each step of the workflow (CN-20): stop after the step and wait for
-- the owner, and the extra sections its document must have besides the template's own.
ALTER TABLE workflow_steps ADD COLUMN pause INTEGER NOT NULL DEFAULT 0 CHECK (pause IN (0, 1));
ALTER TABLE workflow_steps ADD COLUMN sections TEXT NOT NULL DEFAULT '[]';
