-- The model each persona version runs with (CN-54), passed to `agent-ctl run --model`.
-- NULL leaves the choice to the engine's own configuration.
ALTER TABLE persona_versions ADD COLUMN model TEXT;
ALTER TABLE team_template ADD COLUMN model TEXT;
