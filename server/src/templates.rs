//! What new cases start from: the team template (CN-50) and workflows saved from a case
//! (CN-21). A case copies both when it is created, so changing a template never changes a case.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior::Immediate, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Studio,
    error::{Error, Result},
    model::{Persona, clean_model, clean_text, default_team},
    store::{ENGINES, now, require_case},
    workflow::{Step, StepSetting, check_settings, default_steps, workflow_view},
};

/// The engine of a template agent the owner has not changed.
pub(crate) const DEFAULT_ENGINE: &str = "claude";
const MAX_TEMPLATE_NAME: usize = 80;

/// One agent of the team template.
#[derive(Debug, Serialize)]
pub(crate) struct TemplateAgent {
    pub slot: String,
    pub engine: String,
    pub model: Option<String>,
    pub persona: Persona,
    /// When the owner last changed it; absent while it is Studio's built-in persona.
    pub updated_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditTemplateAgent {
    pub engine: String,
    #[serde(default)]
    pub model: Option<String>,
    pub persona: Persona,
}

/// A document step of a saved workflow; the agent is named by its team slot.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TemplateStep {
    step: Step,
    slot: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    inputs: Option<Vec<usize>>,
    pause: bool,
    sections: Vec<String>,
    #[serde(default)]
    max_fixes: Option<u32>,
}

#[derive(Debug, Serialize)]
pub(crate) struct WorkflowTemplate {
    id: Uuid,
    name: String,
    steps: Vec<TemplateStep>,
    reviewer: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveWorkflow {
    pub name: String,
}

/// The team a new case starts with, in slot order.
pub(crate) fn team(db: &Connection) -> Result<Vec<TemplateAgent>> {
    let mut stmt =
        db.prepare("SELECT engine, profile, updated_at, model FROM team_template WHERE slot = ?1")?;
    default_team()
        .map(|(slot, persona)| {
            let saved: Option<(String, String, String, Option<String>)> = stmt
                .query_row([slot], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .optional()?;
            Ok(match saved {
                Some((engine, profile, updated_at, model)) => TemplateAgent {
                    slot: slot.into(),
                    engine,
                    model,
                    persona: serde_json::from_str(&profile)?,
                    updated_at: Some(updated_at),
                },
                None => TemplateAgent {
                    slot: slot.into(),
                    engine: DEFAULT_ENGINE.into(),
                    model: None,
                    persona,
                    updated_at: None,
                },
            })
        })
        .collect()
}

/// The document steps and the reviewer of a new case, from a saved workflow or Studio's
/// own, with the agents of its new team (`slot` → agent id).
pub(crate) fn new_case_steps(
    db: &Connection,
    template: Option<Uuid>,
    team: &HashMap<String, Uuid>,
) -> Result<(Vec<StepSetting>, Uuid)> {
    let agent = |slot: &str| {
        team.get(slot)
            .copied()
            .ok_or_else(|| Error::invalid("Mẫu quy trình nhắc tới một agent không có trong đội."))
    };
    let Some(id) = template else {
        let steps = default_steps()
            .map(|step| {
                Ok(StepSetting {
                    step: Some(step),
                    kind: Some(step.kind()),
                    agent_id: agent(&step.name())?,
                    title: None,
                    inputs: None,
                    pause: false,
                    sections: Vec::new(),
                    max_fixes: None,
                })
            })
            .collect::<Result<_>>()?;
        return Ok((steps, agent("reviewer")?));
    };
    let template = find_workflow(db, id).map_err(|error| match error {
        Error::NotFound => Error::invalid("Mẫu quy trình này không còn. Hãy chọn mẫu khác."),
        error => error,
    })?;
    let mut steps = template
        .steps
        .iter()
        .map(|step| {
            Ok(StepSetting {
                step: Some(step.step),
                kind: Some(step.step.kind()),
                agent_id: agent(&step.slot)?,
                title: step.title.clone(),
                inputs: step.inputs.clone(),
                pause: step.pause,
                sections: step.sections.clone(),
                max_fixes: step.max_fixes,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    check_settings(&mut steps)?;
    Ok((steps, agent(&template.reviewer)?))
}

fn find_workflow(db: &Connection, id: Uuid) -> Result<WorkflowTemplate> {
    db.query_row(
        "SELECT id, name, steps, reviewer, created_at FROM workflow_templates WHERE id = ?1",
        [id],
        read_workflow,
    )
    .optional()?
    .ok_or(Error::NotFound)?
}

fn read_workflow(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<WorkflowTemplate>> {
    let steps: String = row.get(2)?;
    Ok(Ok(WorkflowTemplate {
        id: row.get(0)?,
        name: row.get(1)?,
        steps: match serde_json::from_str(&steps) {
            Ok(steps) => steps,
            Err(error) => return Ok(Err(error.into())),
        },
        reviewer: row.get(3)?,
        created_at: row.get(4)?,
    }))
}

fn slot_of(db: &Connection, case_id: Uuid, agent: Uuid) -> Result<String> {
    db.query_row(
        "SELECT slot FROM agents WHERE case_id = ?1 AND id = ?2",
        params![case_id, agent],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(Error::NotFound)
}

fn require_slot(slot: &str) -> Result<()> {
    if default_team().any(|(known, _)| known == slot) {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

impl Studio {
    pub(crate) fn team_template(&self) -> Result<Vec<TemplateAgent>> {
        team(&self.db()?)
    }

    /// Changes one agent of the team template. Cases that already exist keep their team.
    pub(crate) fn edit_team_template(
        &self,
        slot: String,
        mut edit: EditTemplateAgent,
    ) -> Result<TemplateAgent> {
        require_slot(&slot)?;
        edit.persona.validate()?;
        if !ENGINES.contains(&edit.engine.as_str()) {
            return Err(Error::invalid("Studio chưa hỗ trợ engine này."));
        }
        let model = clean_model(edit.model)?;
        let db = self.db()?;
        db.execute(
            "INSERT INTO team_template (slot, engine, profile, updated_at, model)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (slot) DO UPDATE SET
                 engine = excluded.engine, profile = excluded.profile,
                 updated_at = excluded.updated_at, model = excluded.model",
            params![
                slot,
                edit.engine,
                serde_json::to_string(&edit.persona)?,
                now(),
                model
            ],
        )?;
        self.template_agent(&db, &slot)
    }

    /// Puts Studio's built-in persona back in one slot of the team template.
    pub(crate) fn reset_team_template(&self, slot: String) -> Result<TemplateAgent> {
        require_slot(&slot)?;
        let db = self.db()?;
        db.execute("DELETE FROM team_template WHERE slot = ?1", [&slot])?;
        self.template_agent(&db, &slot)
    }

    fn template_agent(&self, db: &Connection, slot: &str) -> Result<TemplateAgent> {
        team(db)?
            .into_iter()
            .find(|agent| agent.slot == slot)
            .ok_or(Error::NotFound)
    }

    pub(crate) fn workflow_templates(&self) -> Result<Vec<WorkflowTemplate>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, name, steps, reviewer, created_at FROM workflow_templates
             ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], read_workflow)?;
        rows.map(|row| row?).collect()
    }

    /// Saves the workflow of a case, as it is stored, as a template for new cases.
    pub(crate) fn save_workflow_template(
        &self,
        case_id: Uuid,
        mut save: SaveWorkflow,
    ) -> Result<WorkflowTemplate> {
        clean_text(&mut save.name, MAX_TEMPLATE_NAME, "Tên mẫu", true)?;
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        let view = workflow_view(&txn, case_id, self.0.config.review_fixes)?;
        let reviewer = view
            .reviewer_id
            .ok_or_else(|| Error::invalid("Quy trình của hồ sơ chưa có Reviewer."))?;
        let steps = view
            .steps
            .into_iter()
            .map(|setting| {
                Ok(TemplateStep {
                    step: setting.step.ok_or(Error::NotFound)?,
                    slot: slot_of(&txn, case_id, setting.agent_id)?,
                    title: setting.title,
                    inputs: setting.inputs,
                    pause: setting.pause,
                    sections: setting.sections,
                    max_fixes: setting.max_fixes,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        // SQLite folds only ASCII case, and these names are Vietnamese.
        let wanted = save.name.to_lowercase();
        let taken = txn
            .prepare("SELECT name FROM workflow_templates")?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .iter()
            .any(|name| name.to_lowercase() == wanted);
        if taken {
            return Err(Error::Conflict(
                "Đã có mẫu quy trình tên này. Hãy đặt tên khác.",
            ));
        }
        let template = WorkflowTemplate {
            id: Uuid::new_v4(),
            name: save.name,
            steps,
            reviewer: slot_of(&txn, case_id, reviewer)?,
            created_at: now(),
        };
        txn.execute(
            "INSERT INTO workflow_templates (id, name, steps, reviewer, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                template.id,
                template.name,
                serde_json::to_string(&template.steps)?,
                template.reviewer,
                template.created_at
            ],
        )?;
        txn.commit()?;
        Ok(template)
    }

    /// Deletes a saved workflow. Cases created from it keep their own copy.
    pub(crate) fn delete_workflow_template(&self, id: Uuid) -> Result<()> {
        let deleted = self
            .db()?
            .execute("DELETE FROM workflow_templates WHERE id = ?1", [id])?;
        if deleted == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }
}
