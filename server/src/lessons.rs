//! Lessons an agent draws from the documents the owner accepted (CN-51). The agent proposes
//! them in a run of its own; only the ones the owner approves reach its later runs, as part of
//! its persona snapshot and no other agent's. Lessons live in Studio's database, which agents
//! cannot read, rather than in the workspace, which they can write to.

use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior::Immediate, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Studio,
    conversation::ContextFile,
    error::{Error, Result},
    files::{open_dir, read_text_at},
    model::Agent,
    runs::{RunRequest, RunSummary, find_run},
    store::{now, require_case, touch_case},
    teams, workflow,
};

/// The file a lesson run writes.
pub(crate) const LESSONS_FILE: &str = "bai-hoc.json";
/// The most lessons one run may propose.
const MAX_PROPOSED: usize = 3;
/// The most approved lessons one agent, or one slot of the team template, carries.
const MAX_APPROVED: usize = 20;
const MAX_TEXT: usize = 300;
const MAX_REASON: usize = 600;
const MAX_FILE: u64 = 64 * 1024;
const FROM_TEMPLATE: &str = "Từ Mẫu đội.";
/// The context file listing lessons the owner turned down.
const DECLINED_FILE: &str = "bai-hoc-khong-dung.md";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LessonStatus {
    /// Waiting for the owner.
    Proposed,
    /// Loaded into the agent's runs.
    Approved,
    Rejected,
    /// Approved once, then taken back.
    Revoked,
}

impl LessonStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Revoked => "revoked",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        [
            Self::Proposed,
            Self::Approved,
            Self::Rejected,
            Self::Revoked,
        ]
        .into_iter()
        .find(|status| status.as_str() == value)
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Lesson {
    pub id: Uuid,
    pub agent_id: Uuid,
    pub text: String,
    /// Where the agent learnt it.
    pub reason: String,
    pub status: LessonStatus,
    /// Copied from the team template when the case was created.
    pub from_template: bool,
    /// The owner copied it to the team template.
    pub in_template: bool,
    pub created_at: String,
    pub decided_at: Option<String>,
}

/// Whether an agent of the case has accepted documents to learn from, and its latest lesson run.
#[derive(Debug, Serialize)]
pub(crate) struct Learner {
    pub agent_id: Uuid,
    pub documents: Vec<String>,
    pub run: Option<RunSummary>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CaseLessons {
    pub lessons: Vec<Lesson>,
    pub agents: Vec<Learner>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeLessons {
    pub agent_id: Uuid,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonAction {
    /// Approves a lesson, or edits one already approved.
    Approve,
    Reject,
    Revoke,
    /// Copies an approved lesson to the team template, for new cases.
    Template,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecideLesson {
    pub action: LessonAction,
    /// The owner's wording, when approving.
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct TemplateLesson {
    pub id: Uuid,
    pub team: String,
    pub slot: String,
    pub text: String,
    pub created_at: String,
}

/// What a lesson run writes.
#[derive(Deserialize)]
struct Proposal {
    lessons: Vec<Proposed>,
}

#[derive(Deserialize)]
struct Proposed {
    text: String,
    #[serde(default)]
    reason: String,
}

const LESSON_FIELDS: &str = "l.id, l.agent_id, l.text, l.reason, l.status, l.run_id IS NULL,
    EXISTS(SELECT 1 FROM template_lessons t WHERE t.source = l.id), l.created_at, l.decided_at";

fn read_lesson(row: &Row<'_>) -> rusqlite::Result<Lesson> {
    let status: String = row.get(4)?;
    Ok(Lesson {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        text: row.get(2)?,
        reason: row.get(3)?,
        status: LessonStatus::parse(&status).ok_or_else(|| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                format!("unknown lesson status {status}").into(),
            )
        })?,
        from_template: row.get(5)?,
        in_template: row.get(6)?,
        created_at: row.get(7)?,
        decided_at: row.get(8)?,
    })
}

/// One line of plain words; blank lines and runs of spaces would only blur the persona.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_lesson(text: &str) -> Result<String> {
    let text = one_line(text);
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return Err(Error::invalid(format!(
            "Bài học cần từ 1 đến {MAX_TEXT} ký tự."
        )));
    }
    Ok(text)
}

/// The texts of the approved lessons of an agent, oldest first.
pub(crate) fn approved(db: &Connection, agent_id: Uuid) -> Result<Vec<String>> {
    let mut stmt = db.prepare(
        "SELECT text FROM lessons WHERE agent_id = ?1 AND status = 'approved'
         ORDER BY created_at, id",
    )?;
    let texts = stmt
        .query_map([agent_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(texts)
}

/// Gives a new case's agent the lessons its team's template keeps for its slot.
pub(crate) fn copy_template(
    db: &Connection,
    case_id: Uuid,
    team: &str,
    agent: &Agent,
    date: &str,
) -> Result<()> {
    let mut stmt = db.prepare(
        "SELECT text FROM template_lessons WHERE team = ?1 AND slot = ?2
         ORDER BY created_at, id",
    )?;
    let texts = stmt
        .query_map([team, &agent.slot], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for text in texts {
        db.execute(
            "INSERT INTO lessons (id, case_id, agent_id, run_id, text, reason, status,
                                  created_at, decided_at)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, 'approved', ?6, ?6)",
            params![Uuid::new_v4(), case_id, agent.id, text, FROM_TEMPLATE, date],
        )?;
    }
    Ok(())
}

fn case_agents(db: &Connection, case_id: Uuid) -> Result<Vec<Uuid>> {
    let mut stmt = db.prepare("SELECT id FROM agents WHERE case_id = ?1 ORDER BY rowid")?;
    let ids = stmt
        .query_map([case_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

fn latest_run(db: &Connection, case_id: Uuid, agent_id: Uuid) -> Result<Option<RunSummary>> {
    let id: Option<Uuid> = db
        .query_row(
            "SELECT id FROM runs WHERE case_id = ?1 AND agent_id = ?2 AND lessons = 1
             ORDER BY ordinal DESC LIMIT 1",
            params![case_id, agent_id],
            |row| row.get(0),
        )
        .optional()?;
    id.map(|id| find_run(db, case_id, id)).transpose()
}

/// A lesson run needs accepted documents of the agent, and none of its lesson runs pending.
pub(crate) fn require_learnable(db: &Connection, case_id: Uuid, agent_id: Uuid) -> Result<()> {
    if workflow::accepted_by(db, case_id, agent_id)?.is_empty() {
        return Err(Error::Conflict(
            "Agent này chưa có tài liệu nào được bạn chấp nhận.",
        ));
    }
    let pending: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM runs WHERE case_id = ?1 AND agent_id = ?2 AND lessons = 1
                       AND status IN ('queued', 'running', 'cancel_requested'))",
        params![case_id, agent_id],
        |row| row.get(0),
    )?;
    if pending {
        return Err(Error::Conflict("Agent này đang rút bài học."));
    }
    Ok(())
}

/// The goal of a lesson run and the snapshot it reads: each accepted document and the remarks
/// on its earlier versions.
pub(crate) fn prepare(
    db: &Connection,
    case_id: Uuid,
    agent_id: Uuid,
) -> Result<(String, Vec<ContextFile>)> {
    let documents = workflow::accepted_by(db, case_id, agent_id)?;
    if documents.is_empty() {
        return Err(Error::Conflict(
            "Agent này chưa có tài liệu nào được bạn chấp nhận.",
        ));
    }
    let mut files = Vec::new();
    let mut listed = Vec::new();
    for document in documents {
        let notes = format!("nhan-xet-{}", document.file);
        let mut text = format!("# Nhận xét về «{}»\n\n", document.title);
        if document.remarks.is_empty() {
            text += "Không có nhận xét: Reviewer cho đạt và chủ dự án chấp nhận ngay.\n";
        }
        for (version, remark) in &document.remarks {
            text += &format!("## Bản v{version}\n\n{remark}\n");
        }
        listed.push(format!(
            "- «{}»: bản đã chấp nhận {}, nhận xét {notes}",
            document.title, document.file
        ));
        files.push((document.file, document.content));
        files.push((notes, text));
    }
    // What the owner turned down, so that the agent does not offer it again.
    let declined: Vec<String> = db
        .prepare(
            "SELECT text FROM lessons WHERE agent_id = ?1 AND status IN ('rejected', 'revoked')
             ORDER BY created_at, id",
        )?
        .query_map([agent_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let declined_rule = if declined.is_empty() {
        String::new()
    } else {
        let text = declined
            .iter()
            .map(|lesson| format!("- {lesson}\n"))
            .collect::<String>();
        files.push((
            DECLINED_FILE.into(),
            format!("# Bài học chủ dự án không dùng\n\n{text}"),
        ));
        listed.push(format!("- {DECLINED_FILE}: bài học chủ dự án không dùng"));
        format!(
            "- Không đề xuất lại bài học hay ý tương tự trong {DECLINED_FILE}: chủ dự án đã \
             từ chối hoặc thu hồi.\n"
        )
    };
    let goal = format!(
        "Chủ dự án đã chấp nhận các tài liệu bạn viết. Thư mục ảnh chụp ghi ở cuối có:\n{}\n\n\
         Rút ra tối đa {MAX_PROPOSED} bài học giúp bạn làm tốt hơn ở những hồ sơ sau.\n\n\
         Quy tắc:\n\
         - Mỗi bài học là một câu chỉ dẫn ngắn, tối đa {MAX_TEXT} ký tự, dùng được cho hồ sơ \
         khác: không chứa tên riêng, số liệu hay chi tiết riêng của hồ sơ này.\n\
         - Chỉ dựa vào điều đã xảy ra: Reviewer chưa đạt, chủ dự án yêu cầu sửa, hoặc cách làm \
         đã được chấp nhận. Không bịa.\n\
         - Không lặp lại bài học bạn đã có (trong persona, mục «Bài học đã được chủ dự án \
         duyệt»).\n\
         {declined_rule}\
         - Không có gì đáng học thì để danh sách rỗng.\n\
         - Ghi {LESSONS_FILE}, chỉ chứa JSON dạng \
         {{\"lessons\": [{{\"text\": \"…\", \"reason\": \"…\"}}]}}. «reason» nói ngắn bài \
         học rút từ đâu. Viết tiếng Việt.",
        listed.join("\n"),
    );
    Ok((goal, files))
}

/// Reads the proposal: plain JSON, or JSON in a Markdown code fence.
fn parse(content: &str) -> std::result::Result<Vec<Proposed>, String> {
    let trimmed = content.trim();
    let body = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|rest| rest.trim_end().strip_suffix("```"))
        .unwrap_or(trimmed);
    serde_json::from_str::<Proposal>(body)
        .map(|proposal| proposal.lessons)
        .map_err(|_| format!("{LESSONS_FILE} không đúng dạng JSON đã hẹn."))
}

impl Studio {
    pub(crate) fn case_lessons(&self, case_id: Uuid) -> Result<CaseLessons> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        require_case(&txn, case_id)?;
        let sql = format!(
            "SELECT {LESSON_FIELDS} FROM lessons l WHERE l.case_id = ?1
             ORDER BY l.created_at DESC, l.id"
        );
        let lessons = txn
            .prepare(&sql)?
            .query_map([case_id], read_lesson)?
            .collect::<rusqlite::Result<_>>()?;
        let agents = case_agents(&txn, case_id)?
            .into_iter()
            .map(|agent_id| -> Result<Learner> {
                Ok(Learner {
                    agent_id,
                    documents: workflow::accepted_by(&txn, case_id, agent_id)?
                        .into_iter()
                        .map(|document| document.title)
                        .collect(),
                    run: latest_run(&txn, case_id, agent_id)?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(CaseLessons { lessons, agents })
    }

    /// Queues a run in which the agent proposes lessons, once per key.
    pub(crate) async fn propose_lessons(
        &self,
        case_id: Uuid,
        propose: ProposeLessons,
        key: String,
    ) -> Result<RunSummary> {
        let agent_id = propose.agent_id;
        let request = RunRequest {
            case_id,
            agent_id,
            goal: "lessons".into(),
            output_files: vec![LESSONS_FILE.into()],
            answers: None,
            task: None,
            learn: true,
        };
        let key = format!("lessons:{key}");
        self.start_run(case_id, move |studio| {
            studio.insert_run(case_id, Some(request), None, &key)
        })
        .await
    }

    /// Stores what a lesson run proposed. Unusable output is returned as the reason the run
    /// failed, and nothing is stored.
    pub(crate) fn record_lessons(
        &self,
        db: &Connection,
        case_id: Uuid,
        run_id: Uuid,
        agent_id: Uuid,
    ) -> Result<std::result::Result<(), String>> {
        let workspace = open_dir(&self.workspace(case_id))?;
        let output = PathBuf::from("outputs")
            .join(run_id.to_string())
            .join(LESSONS_FILE);
        let content = match read_text_at(&workspace, &output) {
            Ok(content) if content.len() as u64 <= MAX_FILE => content,
            Ok(_) => return Ok(Err(format!("{LESSONS_FILE} quá dài."))),
            Err(_) => return Ok(Err(format!("Không đọc được {LESSONS_FILE}."))),
        };
        let proposed = match parse(&content) {
            Ok(proposed) => proposed,
            Err(reason) => return Ok(Err(reason)),
        };
        let mut known: Vec<String> = db
            .prepare(
                "SELECT lower(text) FROM lessons
                 WHERE agent_id = ?1 AND status IN ('proposed', 'approved')",
            )?
            .query_map([agent_id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let date = now();
        let mut kept = 0;
        for lesson in proposed {
            // Lessons reach later prompts, so secrets never get that far.
            let text = one_line(&self.0.redaction.mask_text(&lesson.text));
            if text.is_empty() || text.chars().count() > MAX_TEXT {
                continue;
            }
            let lower = text.to_lowercase();
            if known.contains(&lower) {
                continue;
            }
            let reason: String = one_line(&self.0.redaction.mask_text(&lesson.reason))
                .chars()
                .take(MAX_REASON)
                .collect();
            db.execute(
                "INSERT INTO lessons (id, case_id, agent_id, run_id, text, reason, status,
                                      created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'proposed', ?7)",
                params![
                    Uuid::new_v4(),
                    case_id,
                    agent_id,
                    run_id,
                    text,
                    reason,
                    date
                ],
            )?;
            known.push(lower);
            kept += 1;
            if kept == MAX_PROPOSED {
                break;
            }
        }
        Ok(Ok(()))
    }

    pub(crate) fn decide_lesson(
        &self,
        case_id: Uuid,
        id: Uuid,
        decision: DecideLesson,
    ) -> Result<Lesson> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let sql =
            format!("SELECT {LESSON_FIELDS} FROM lessons l WHERE l.case_id = ?1 AND l.id = ?2");
        let lesson = txn
            .query_row(&sql, params![case_id, id], read_lesson)
            .optional()?
            .ok_or(Error::NotFound)?;
        let date = now();
        let set = |status: LessonStatus, text: &str| -> Result<()> {
            txn.execute(
                "UPDATE lessons SET status = ?1, text = ?2, decided_at = ?3 WHERE id = ?4",
                params![status.as_str(), text, date, id],
            )?;
            Ok(())
        };
        match decision.action {
            LessonAction::Approve => {
                let text = match &decision.text {
                    Some(text) => clean_lesson(&self.0.redaction.mask_text(text))?,
                    None => lesson.text.clone(),
                };
                if lesson.status != LessonStatus::Approved {
                    let count: u32 = txn.query_row(
                        "SELECT count(*) FROM lessons WHERE agent_id = ?1 AND status = 'approved'",
                        [lesson.agent_id],
                        |row| row.get(0),
                    )?;
                    if count as usize >= MAX_APPROVED {
                        return Err(Error::Conflict(
                            "Agent này đã có 20 bài học đang dùng. Thu hồi bớt rồi duyệt tiếp.",
                        ));
                    }
                }
                set(LessonStatus::Approved, &text)?;
            }
            LessonAction::Reject if lesson.status == LessonStatus::Proposed => {
                set(LessonStatus::Rejected, &lesson.text)?;
            }
            LessonAction::Revoke if lesson.status == LessonStatus::Approved => {
                set(LessonStatus::Revoked, &lesson.text)?;
            }
            LessonAction::Template if lesson.status == LessonStatus::Approved => {
                if !lesson.in_template {
                    let slot: String = txn.query_row(
                        "SELECT slot FROM agents WHERE id = ?1",
                        [lesson.agent_id],
                        |row| row.get(0),
                    )?;
                    let team = teams::case_team(&txn, case_id)?.id;
                    let count: u32 = txn.query_row(
                        "SELECT count(*) FROM template_lessons WHERE team = ?1 AND slot = ?2",
                        [team, &slot],
                        |row| row.get(0),
                    )?;
                    if count as usize >= MAX_APPROVED {
                        return Err(Error::Conflict(
                            "Mẫu đội đã có 20 bài học cho vai trò này. Xóa bớt ở màn Mẫu trước.",
                        ));
                    }
                    // The same words twice would only repeat themselves in every new case.
                    let known: bool = txn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM template_lessons
                                       WHERE team = ?1 AND slot = ?2 AND text = ?3)",
                        params![team, slot, lesson.text],
                        |row| row.get(0),
                    )?;
                    if !known {
                        txn.execute(
                            "INSERT INTO template_lessons (id, team, slot, text, source,
                                                           created_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                            params![Uuid::new_v4(), team, slot, lesson.text, id, date],
                        )?;
                    }
                }
            }
            LessonAction::Reject => {
                return Err(Error::Conflict("Chỉ từ chối được bài học đang chờ duyệt."));
            }
            LessonAction::Revoke => {
                return Err(Error::Conflict("Chỉ thu hồi được bài học đang dùng."));
            }
            LessonAction::Template => {
                return Err(Error::Conflict(
                    "Chỉ chép được bài học đã duyệt vào Mẫu đội.",
                ));
            }
        }
        touch_case(&txn, case_id, &date)?;
        let lesson = txn.query_row(&sql, params![case_id, id], read_lesson)?;
        txn.commit()?;
        Ok(lesson)
    }

    pub(crate) fn delete_lesson(&self, case_id: Uuid, id: Uuid) -> Result<()> {
        let db = self.db()?;
        if db.execute(
            "DELETE FROM lessons WHERE case_id = ?1 AND id = ?2",
            params![case_id, id],
        )? == 0
        {
            return Err(Error::NotFound);
        }
        touch_case(&db, case_id, &now())?;
        Ok(())
    }

    pub(crate) fn template_lessons(&self) -> Result<Vec<TemplateLesson>> {
        let db = self.db()?;
        let mut stmt = db.prepare(
            "SELECT id, team, slot, text, created_at FROM template_lessons
             ORDER BY team, slot, created_at, id",
        )?;
        let lessons = stmt
            .query_map([], |row| {
                Ok(TemplateLesson {
                    id: row.get(0)?,
                    team: row.get(1)?,
                    slot: row.get(2)?,
                    text: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(lessons)
    }

    pub(crate) fn delete_template_lesson(&self, id: Uuid) -> Result<()> {
        let db = self.db()?;
        if db.execute("DELETE FROM template_lessons WHERE id = ?1", [id])? == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }
}

/// How many lessons of the case wait for the owner (CN-55).
pub(crate) fn proposed_count(db: &Connection, case_id: Uuid) -> Result<u32> {
    Ok(db.query_row(
        "SELECT count(*) FROM lessons WHERE case_id = ?1 AND status = 'proposed'",
        [case_id],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposals_are_read_from_plain_or_fenced_json() {
        let plain = r#"{"lessons": [{"text": "Luôn nêu phương án tối thiểu.", "reason": "Bạn yêu cầu sửa"}]}"#;
        assert_eq!(
            parse(plain).unwrap()[0].text,
            "Luôn nêu phương án tối thiểu."
        );
        let fenced = format!("```json\n{plain}\n```\n");
        assert_eq!(parse(&fenced).unwrap().len(), 1);
        assert!(parse(r#"{"lessons": []}"#).unwrap().is_empty());
        assert!(parse("Bài học: nêu phương án").is_err());
    }

    #[test]
    fn a_lesson_is_one_short_line() {
        assert_eq!(
            clean_lesson("  Ghi rõ\n\nnguồn  số liệu ").unwrap(),
            "Ghi rõ nguồn số liệu"
        );
        assert!(clean_lesson(" \n ").is_err());
        assert!(clean_lesson(&"a".repeat(MAX_TEXT + 1)).is_err());
    }
}
