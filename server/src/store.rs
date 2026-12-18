use std::{
    fs::{self, File},
    path::PathBuf,
    time::Duration,
};

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior::Immediate, params};
use uuid::Uuid;

use crate::{
    Studio,
    error::{Error, Result},
    files::{atomic_write, private_dir},
    lessons,
    model::{
        Agent, Case, CaseSummary, DeleteCase, EditCase, EditPersona, Input, NewCase,
        RestorePersona, clean_model, clean_text,
    },
    teams::INTAKE,
    templates, workflow,
};

pub(crate) const ENGINES: &[&str] = &["claude", "codex", "antigravity"];

impl Studio {
    pub(crate) fn initialize(&self) -> Result<()> {
        private_dir(&self.0.config.data_dir.join("workspaces"))?;
        private_dir(&self.0.config.data_dir.join("runs"))?;
        let mut db = self.db()?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        // Rebuilding a table other tables point to needs foreign keys off; they are checked
        // before the migration commits. The pragma does nothing inside a transaction.
        db.pragma_update(None, "foreign_keys", "OFF")?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let version: u32 = txn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > 11 {
            return Err(Error::invalid(
                "Phiên bản dữ liệu mới hơn bản Studio hiện tại.",
            ));
        }
        if version == 0 {
            txn.execute_batch(include_str!("../migrations/001_initial.sql"))?;
        }
        if version < 2 {
            txn.execute_batch(include_str!("../migrations/002_run_lifecycle.sql"))?;
        }
        if version < 3 {
            txn.execute_batch(include_str!("../migrations/003_conversation.sql"))?;
        }
        if version < 4 {
            txn.execute_batch(include_str!("../migrations/004_workflow.sql"))?;
            txn.pragma_update(None, "user_version", 4)?;
        }
        if version < 5 {
            txn.execute_batch(include_str!("../migrations/005_review.sql"))?;
            txn.pragma_update(None, "user_version", 5)?;
        }
        if version < 6 {
            txn.execute_batch(include_str!("../migrations/006_case_admin.sql"))?;
            txn.pragma_update(None, "user_version", 6)?;
        }
        if version < 7 {
            txn.execute_batch(include_str!("../migrations/007_templates.sql"))?;
            txn.pragma_update(None, "user_version", 7)?;
        }
        if version < 8 {
            txn.execute_batch(include_str!("../migrations/008_settings.sql"))?;
            txn.pragma_update(None, "user_version", 8)?;
        }
        if version < 9 {
            txn.execute_batch(include_str!("../migrations/009_models.sql"))?;
            txn.pragma_update(None, "user_version", 9)?;
        }
        if version < 10 {
            txn.execute_batch(include_str!("../migrations/010_lessons.sql"))?;
            txn.pragma_update(None, "user_version", 10)?;
        }
        if version < 11 {
            txn.execute_batch(include_str!("../migrations/011_teams.sql"))?;
            txn.pragma_update(None, "user_version", 11)?;
        }
        let broken: Option<String> = txn
            .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
            .optional()?;
        if let Some(table) = broken {
            return Err(Error::invalid(format!(
                "Dữ liệu hỏng liên kết ở bảng {table}, Studio không nâng cấp."
            )));
        }
        self.load_settings(&txn)?;
        self.recover_runs(&txn)?;
        self.recover_inputs(&txn)?;
        txn.commit()?;
        Ok(())
    }

    pub(crate) fn db(&self) -> Result<Connection> {
        let db = Connection::open(self.0.config.data_dir.join("studio.sqlite3"))?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        Ok(db)
    }

    pub(crate) fn workspace(&self, id: Uuid) -> PathBuf {
        self.0
            .config
            .data_dir
            .join("workspaces")
            .join(id.to_string())
    }

    pub(crate) fn create_case(&self, mut request: NewCase) -> Result<Case> {
        clean_text(&mut request.name, 120, "Tên hồ sơ", true)?;
        clean_text(&mut request.description, 2000, "Mô tả", false)?;
        let id = Uuid::new_v4();
        let created_at = now();
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let chosen =
            templates::new_case_team(&txn, request.team.as_deref(), request.workflow_template)?;
        txn.execute(
            "INSERT INTO cases (id, name, description, created_at, updated_at, team)
             VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
            params![id, request.name, request.description, created_at, chosen.id],
        )?;
        // A new case copies its team's template (CN-50, CN-57) and, when chosen, a saved
        // workflow (CN-21).
        let mut team = Vec::new();
        for template in templates::team(&txn, chosen)? {
            let agent = Agent {
                id: Uuid::new_v4(),
                slot: template.slot,
                version: 1,
                engine: template.engine,
                model: template.model,
                created_at: created_at.clone(),
                persona: template.persona,
            };
            txn.execute(
                "INSERT INTO agents VALUES (?1, ?2, ?3, 1)",
                params![agent.id, id, agent.slot],
            )?;
            txn.execute(
                "INSERT INTO persona_versions (agent_id, version, engine, profile, created_at, model)
                 VALUES (?1, 1, ?2, ?3, ?4, ?5)",
                params![
                    agent.id,
                    agent.engine,
                    serde_json::to_string(&agent.persona)?,
                    created_at,
                    agent.model
                ],
            )?;
            lessons::copy_template(&txn, id, chosen.id, &agent, &created_at)?;
            team.push(agent);
        }
        let slots: std::collections::HashMap<String, Uuid> = team
            .iter()
            .map(|agent| (agent.slot.clone(), agent.id))
            .collect();
        let (mut steps, reviewer) =
            templates::new_case_steps(&txn, chosen, request.workflow_template, &slots)?;
        workflow::number_steps(&txn, id, &mut steps)?;
        workflow::write_steps(&txn, id, slots.get(INTAKE).copied(), &steps, reviewer)?;

        let workspace = self.workspace(id);
        let stage = tempfile::tempdir_in(workspace.parent().expect("workspaces root"))?;
        for dir in ["inputs", "conversation", "outputs", "reviews"] {
            private_dir(&stage.path().join(dir))?;
        }
        for agent in &team {
            self.write_profile_file(agent)?;
        }
        File::open(stage.path())?.sync_all()?;
        fs::rename(stage.path(), &workspace)?;
        let commit = (|| -> Result<()> {
            File::open(workspace.parent().expect("workspaces root"))?.sync_all()?;
            txn.commit()?;
            Ok(())
        })();
        if let Err(error) = commit {
            let _ = fs::remove_dir_all(&workspace);
            return Err(error);
        }
        Ok(Case {
            id,
            name: request.name,
            description: request.description,
            team: chosen.id.into(),
            updated_at: created_at.clone(),
            created_at,
            archived_at: None,
        })
    }

    /// The cases of the main list, or the archived ones.
    pub(crate) fn cases(&self, query: Option<String>, archived: bool) -> Result<Vec<CaseSummary>> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        let cases = {
            let mut stmt = txn.prepare(&format!(
                "SELECT {CASE_FIELDS} FROM cases WHERE (archived_at IS NOT NULL) = ?1
                 ORDER BY updated_at DESC, id"
            ))?;
            stmt.query_map([archived], read_case)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let query = query.unwrap_or_default().trim().to_lowercase();
        cases
            .into_iter()
            .filter(|case| case.name.to_lowercase().contains(&query))
            .map(|case| summarize(&txn, case))
            .collect()
    }

    pub(crate) fn case(&self, id: Uuid) -> Result<CaseSummary> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        let case = find_case(&txn, id)?;
        summarize(&txn, case)
    }

    /// Renames, describes, archives or restores a case (CN-04).
    pub(crate) fn edit_case(&self, id: Uuid, mut edit: EditCase) -> Result<CaseSummary> {
        if let Some(name) = &mut edit.name {
            clean_text(name, 120, "Tên hồ sơ", true)?;
        }
        if let Some(description) = &mut edit.description {
            clean_text(description, 2000, "Mô tả", false)?;
        }
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let mut case = find_case(&txn, id)?;
        let date = now();
        case.name = edit.name.unwrap_or(case.name);
        case.description = edit.description.unwrap_or(case.description);
        match edit.archived {
            Some(true) if case.archived_at.is_none() => case.archived_at = Some(date.clone()),
            Some(false) => case.archived_at = None,
            _ => {}
        }
        case.updated_at = date;
        txn.execute(
            "UPDATE cases SET name = ?1, description = ?2, archived_at = ?3, updated_at = ?4
             WHERE id = ?5",
            params![
                case.name,
                case.description,
                case.archived_at,
                case.updated_at,
                id
            ],
        )?;
        let summary = summarize(&txn, case)?;
        txn.commit()?;
        Ok(summary)
    }

    /// Deletes a case, its records and its files for good (CN-05). Refused while any run of the
    /// case is queued or running, and unless `confirm` repeats the case's name exactly.
    pub(crate) fn delete_case(&self, id: Uuid, confirm: DeleteCase) -> Result<()> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let case = find_case(&txn, id)?;
        if confirm.name.trim() != case.name {
            return Err(Error::invalid("Tên nhập lại không khớp tên hồ sơ."));
        }
        let pending: bool = txn.query_row(
            "SELECT EXISTS(SELECT 1 FROM runs WHERE case_id = ?1
                           AND status IN ('queued', 'running', 'cancel_requested'))",
            [id],
            |row| row.get(0),
        )?;
        if pending {
            return Err(Error::Conflict(
                "Hồ sơ đang có lượt chạy. Hãy dừng hoặc chờ xong rồi xóa.",
            ));
        }
        let ids = |sql: &str| -> Result<Vec<Uuid>> {
            let mut stmt = txn.prepare(sql)?;
            let rows = stmt.query_map([id], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let runs = ids("SELECT id FROM runs WHERE case_id = ?1")?;
        let agents = ids("SELECT id FROM agents WHERE case_id = ?1")?;
        // Children first; `agents` points back at `persona_versions` only through a deferred key.
        for sql in [
            "DELETE FROM decisions WHERE document_ordinal IN
                 (SELECT ordinal FROM documents WHERE case_id = ?1)",
            "DELETE FROM reviews WHERE document_ordinal IN
                 (SELECT ordinal FROM documents WHERE case_id = ?1)
                 OR run_id IN (SELECT id FROM runs WHERE case_id = ?1)",
            "DELETE FROM documents WHERE case_id = ?1",
            "DELETE FROM lessons WHERE case_id = ?1",
            "DELETE FROM run_logs WHERE run_id IN (SELECT id FROM runs WHERE case_id = ?1)",
            "DELETE FROM runs WHERE case_id = ?1",
            "DELETE FROM messages WHERE case_id = ?1",
            "DELETE FROM requirement_versions WHERE case_id = ?1",
            "DELETE FROM inputs WHERE case_id = ?1",
            "DELETE FROM workflow_steps WHERE case_id = ?1",
            "DELETE FROM persona_versions WHERE agent_id IN
                 (SELECT id FROM agents WHERE case_id = ?1)",
            "DELETE FROM agents WHERE case_id = ?1",
            "DELETE FROM cases WHERE id = ?1",
        ] {
            txn.execute(sql, [id])?;
        }
        // Move the files out of sight before the records go, so a failed commit loses nothing
        // that the records still point to, and a crash afterwards leaves only unreachable files.
        let trash = tempfile::tempdir_in(self.0.config.data_dir.join("runs"))?;
        let workspace = self.workspace(id);
        if workspace.exists() {
            fs::rename(&workspace, trash.path().join("workspace"))?;
        }
        if let Err(error) = txn.commit() {
            let _ = fs::rename(trash.path().join("workspace"), &workspace);
            return Err(error.into());
        }
        let data_dir = &self.0.config.data_dir;
        for run in runs {
            let _ = fs::remove_dir_all(data_dir.join("runs").join(run.to_string()));
        }
        for agent in agents {
            let _ = fs::remove_dir_all(data_dir.join("profiles").join(agent.to_string()));
        }
        // `remove_dir_all` does not follow symlinks, so attached folders outside stay intact.
        drop(trash);
        Ok(())
    }

    pub(crate) fn agents(&self, case_id: Uuid) -> Result<Vec<Agent>> {
        let db = self.db()?;
        require_case(&db, case_id)?;
        let mut stmt = db.prepare(
            "SELECT a.id, a.slot, p.version, p.engine, p.created_at, p.profile, p.model
             FROM agents a JOIN persona_versions p ON p.agent_id = a.id AND p.version = a.version
             WHERE a.case_id = ?1
             ORDER BY CASE a.slot WHEN 'intake' THEN 0 WHEN 'reviewer' THEN 2 ELSE 1 END, a.rowid",
        )?;
        let rows = stmt.query_map([case_id], read_agent)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn current_agent(&self, case_id: Uuid, id: Uuid) -> Result<Agent> {
        find_agent(&self.db()?, case_id, id, None)
    }

    pub(crate) fn agent_versions(&self, case_id: Uuid, id: Uuid) -> Result<Vec<Agent>> {
        let db = self.db()?;
        find_agent(&db, case_id, id, None)?;
        let mut stmt = db.prepare(
            "SELECT a.id, a.slot, p.version, p.engine, p.created_at, p.profile, p.model
             FROM agents a JOIN persona_versions p ON p.agent_id = a.id
             WHERE a.id = ?1 ORDER BY p.version DESC",
        )?;
        let rows = stmt.query_map([id], read_agent)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn edit_persona(
        &self,
        case_id: Uuid,
        id: Uuid,
        mut edit: EditPersona,
    ) -> Result<Agent> {
        edit.persona.validate()?;
        if !ENGINES.contains(&edit.engine.as_str()) {
            return Err(Error::invalid("Studio chưa hỗ trợ engine này."));
        }
        let model = clean_model(edit.model)?;
        self.write_persona(case_id, id, edit.version, |_| {
            Ok((edit.engine, model, edit.persona))
        })
    }

    pub(crate) fn restore_persona(
        &self,
        case_id: Uuid,
        id: Uuid,
        restore: RestorePersona,
    ) -> Result<Agent> {
        self.write_persona(case_id, id, restore.version, |db| {
            let previous = find_agent(db, case_id, id, Some(restore.restore_version))?;
            Ok((previous.engine, previous.model, previous.persona))
        })
    }

    fn write_persona(
        &self,
        case_id: Uuid,
        id: Uuid,
        expected_version: u32,
        update: impl FnOnce(&Connection) -> Result<(String, Option<String>, crate::model::Persona)>,
    ) -> Result<Agent> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let mut agent = find_agent(&txn, case_id, id, None)?;
        if agent.version != expected_version {
            return Err(Error::Conflict(
                "Persona đã được sửa ở nơi khác. Hãy tải lại bản mới.",
            ));
        }
        (agent.engine, agent.model, agent.persona) = update(&txn)?;
        agent.version = agent
            .version
            .checked_add(1)
            .ok_or(Error::Conflict("Đã hết số phiên bản persona."))?;
        agent.created_at = now();
        txn.execute(
            "INSERT INTO persona_versions (agent_id, version, engine, profile, created_at, model)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                agent.version,
                agent.engine,
                serde_json::to_string(&agent.persona)?,
                agent.created_at,
                agent.model
            ],
        )?;
        txn.execute(
            "UPDATE agents SET version = ?1 WHERE id = ?2",
            params![agent.version, id],
        )?;
        touch_case(&txn, case_id, &agent.created_at)?;
        self.write_profile_file(&agent)?;
        txn.commit()?;
        Ok(agent)
    }

    fn write_profile_file(&self, agent: &Agent) -> Result<()> {
        let path = self
            .0
            .config
            .data_dir
            .join("profiles")
            .join(agent.id.to_string())
            .join(format!("v{}", agent.version))
            .join("profile.json");
        atomic_write(
            &path,
            &serde_json::to_vec_pretty(&agent.persona.cli_profile(agent, &[]))?,
        )
    }
}

pub(crate) fn find_agent(
    db: &Connection,
    case_id: Uuid,
    id: Uuid,
    version: Option<u32>,
) -> Result<Agent> {
    db.query_row(
        "SELECT a.id, a.slot, p.version, p.engine, p.created_at, p.profile, p.model
         FROM agents a JOIN persona_versions p ON p.agent_id = a.id
         WHERE a.case_id = ?1 AND a.id = ?2 AND p.version = COALESCE(?3, a.version)",
        params![case_id, id, version],
        read_agent,
    )
    .optional()?
    .ok_or(Error::NotFound)
}

pub(crate) fn require_case(db: &Connection, id: Uuid) -> Result<()> {
    db.query_row("SELECT 1 FROM cases WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .ok_or(Error::NotFound)
}

pub(crate) fn require_idle(db: &Connection, id: Uuid) -> Result<()> {
    if db
        .query_row(
            "SELECT 1 FROM runs WHERE case_id = ?1 AND status IN ('running', 'cancel_requested')",
            [id],
            |_| Ok(()),
        )
        .optional()?
        .is_some()
    {
        return Err(Error::Conflict("Hồ sơ đang có lượt chạy."));
    }
    Ok(())
}

pub(crate) fn touch_case(db: &Connection, id: Uuid, date: &str) -> Result<()> {
    db.execute(
        "UPDATE cases SET updated_at = ?1 WHERE id = ?2",
        params![date, id],
    )?;
    Ok(())
}

pub(crate) fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub(crate) fn list_inputs(db: &Connection, case_id: Uuid) -> Result<Vec<Input>> {
    require_case(db, case_id)?;
    let mut stmt = db.prepare(
        "SELECT id, name, source, size, created_at FROM inputs WHERE case_id = ?1 ORDER BY created_at, id",
    )?;
    let rows = stmt.query_map([case_id], read_input)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn find_input(db: &Connection, case_id: Uuid, id: Uuid) -> Result<Input> {
    db.query_row(
        "SELECT id, name, source, size, created_at FROM inputs WHERE case_id = ?1 AND id = ?2",
        params![case_id, id],
        read_input,
    )
    .optional()?
    .ok_or(Error::NotFound)
}

fn read_input(row: &Row<'_>) -> rusqlite::Result<Input> {
    Ok(Input {
        id: row.get(0)?,
        name: row.get(1)?,
        source: row.get(2)?,
        size: row.get(3)?,
        created_at: row.get(4)?,
    })
}

const CASE_FIELDS: &str = "id, name, description, created_at, updated_at, archived_at, team";

fn find_case(db: &Connection, id: Uuid) -> Result<Case> {
    db.query_row(
        &format!("SELECT {CASE_FIELDS} FROM cases WHERE id = ?1"),
        [id],
        read_case,
    )
    .optional()?
    .ok_or(Error::NotFound)
}

fn summarize(db: &Connection, case: Case) -> Result<CaseSummary> {
    Ok(CaseSummary {
        status: workflow::case_status(db, case.id)?,
        waiting: workflow::waiting(db, case.id)?,
        steps: workflow::step_statuses(db, case.id)?,
        reviewed: workflow::has_reviewer(db, case.id)?,
        case,
    })
}

fn read_case(row: &Row<'_>) -> rusqlite::Result<Case> {
    Ok(Case {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        archived_at: row.get(5)?,
        team: row.get(6)?,
    })
}

fn read_agent(row: &Row<'_>) -> rusqlite::Result<Agent> {
    let profile: String = row.get(5)?;
    let persona = serde_json::from_str(&profile).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(Agent {
        id: row.get(0)?,
        slot: row.get(1)?,
        version: row.get(2)?,
        engine: row.get(3)?,
        model: row.get(6)?,
        created_at: row.get(4)?,
        persona,
    })
}
