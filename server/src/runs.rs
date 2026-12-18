use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior::Immediate, params};
use serde::{
    Deserialize, Serialize,
    de::value::{Error as DecodeError, StrDeserializer},
};
use uuid::Uuid;

use crate::{
    Studio,
    conversation::{self, ContextFile},
    error::{Error, Result},
    files::validate_name,
    lessons,
    model::{Agent, Input},
    process::ProcessIdentity,
    store::{find_agent, list_inputs, now, require_case, touch_case},
    workflow::{self, Task},
};

/// Work prepared by Studio's consultation workflow.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RunRequest {
    pub case_id: Uuid,
    pub agent_id: Uuid,
    pub goal: String,
    pub output_files: Vec<String>,
    /// The conversation message this run replies to, for intake turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Uuid>,
    /// The workflow step this run carries out.
    #[serde(default, rename = "step", skip_serializing_if = "Option::is_none")]
    pub task: Option<Task>,
    /// Asks the agent for lessons from the documents the owner accepted (CN-51).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub learn: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Queued,
    Running,
    CancelRequested,
    Succeeded,
    Failed,
    TimedOut,
    AuthOrQuota,
    QuotaExhausted,
    NeedsLogin,
    Interrupted,
    Cancelled,
}

impl RunStatus {
    pub fn is_finished(self) -> bool {
        !matches!(self, Self::Queued | Self::Running | Self::CancelRequested)
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::CancelRequested => "cancel_requested",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::AuthOrQuota => "auth_or_quota",
            Self::QuotaExhausted => "quota_exhausted",
            Self::NeedsLogin => "needs_login",
            Self::Interrupted => "interrupted",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct RunSummary {
    pub id: Uuid,
    pub case_id: Uuid,
    pub agent_id: Uuid,
    pub persona_version: u32,
    pub status: RunStatus,
    pub exit_code: Option<i32>,
    pub queued_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub queue_position: Option<u32>,
    pub resumed_from: Option<Uuid>,
    /// Why Studio rejected the output of a run that the CLI reported as done.
    pub problem: Option<String>,
    /// The workflow task (`analysis`, `strategy`, `review`), or none for a chat turn.
    pub step: Option<String>,
    /// The engine of the persona version that ran.
    pub engine: Option<String>,
    /// Its model; `None` when the engine's default was used.
    pub model: Option<String>,
    /// The run proposed lessons (CN-51).
    pub lessons: bool,
}

pub(crate) struct RunWork {
    pub id: Uuid,
    pub request: RunRequest,
    pub agent: Agent,
    pub inputs: Vec<Input>,
    pub context: Vec<ContextFile>,
    /// The agent's approved lessons, added to its persona for this run.
    pub lessons: Vec<String>,
}

enum Claim {
    Ready(Box<RunWork>),
    Wait,
    Finished,
}

const RUN_FIELDS: &str = "r.id, r.case_id, r.agent_id, r.persona_version, r.status, r.exit_code,
    r.queued_at, r.started_at, r.finished_at, r.resumed_from,
    CASE WHEN r.status = 'queued' THEN 1 + (SELECT count(*) FROM runs waiting
    WHERE waiting.case_id = r.case_id AND waiting.status = 'queued' AND waiting.ordinal < r.ordinal)
    END, r.problem, r.step,
    (SELECT p.engine FROM persona_versions p
     WHERE p.agent_id = r.agent_id AND p.version = r.persona_version),
    (SELECT p.model FROM persona_versions p
     WHERE p.agent_id = r.agent_id AND p.version = r.persona_version), r.lessons";

impl Studio {
    pub async fn enqueue_run(&self, request: RunRequest, key: String) -> Result<RunSummary> {
        validate_request(&request)?;
        self.submit(request.case_id, Some(request), None, key).await
    }

    pub(crate) async fn resume_run(
        &self,
        case_id: Uuid,
        id: Uuid,
        key: String,
    ) -> Result<RunSummary> {
        self.submit(case_id, None, Some(id), key).await
    }

    async fn submit(
        &self,
        case_id: Uuid,
        request: Option<RunRequest>,
        previous: Option<Uuid>,
        key: String,
    ) -> Result<RunSummary> {
        if key.is_empty() || key.len() > 128 || !key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(Error::invalid(
                "Mã chống gửi trùng cần từ 1 đến 128 ký tự ASCII.",
            ));
        }
        self.start_run(case_id, move |studio| {
            studio.insert_run(case_id, request, previous, &key)
        })
        .await
    }

    /// Runs `insert`, then dispatches the run it created.
    pub(crate) async fn start_run(
        &self,
        case_id: Uuid,
        insert: impl FnOnce(Studio) -> Result<(RunSummary, bool)> + Send + 'static,
    ) -> Result<RunSummary> {
        let studio = self.clone();
        // The database write and the dispatch stay owned by Studio if the HTTP caller leaves.
        tokio::spawn(async move {
            let (run, created) = studio.blocking(insert).await?;
            if created {
                studio.notify_runs();
                let worker = studio.clone();
                let id = run.id;
                tokio::spawn(async move {
                    if let Err(error) = worker.drive_run(case_id, id).await {
                        eprintln!(
                            "Studio không cập nhật được lượt chạy: {}",
                            worker.0.redaction.mask(&error.to_string())
                        );
                    }
                });
            }
            Ok(run)
        })
        .await?
    }

    pub(crate) fn insert_run(
        &self,
        case_id: Uuid,
        request: Option<RunRequest>,
        previous: Option<Uuid>,
        key: &str,
    ) -> Result<(RunSummary, bool)> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let (request, payload) = if let Some(id) = previous {
            let original = find_run(&txn, case_id, id)?;
            if !matches!(
                original.status,
                RunStatus::QuotaExhausted
                    | RunStatus::AuthOrQuota
                    | RunStatus::NeedsLogin
                    | RunStatus::Interrupted
                    | RunStatus::Cancelled
                    | RunStatus::Failed
                    | RunStatus::TimedOut
            ) {
                return Err(Error::Conflict("Lượt này chưa thể chạy tiếp."));
            }
            let payload: Option<String> =
                txn.query_row("SELECT request FROM runs WHERE id = ?1", [id], |row| {
                    row.get(0)
                })?;
            let payload =
                payload.ok_or(Error::Conflict("Lượt cũ không còn dữ liệu để chạy tiếp."))?;
            (serde_json::from_str(&payload)?, payload)
        } else {
            let request = request.expect("new run has a request");
            let payload = serde_json::to_string(&request)?;
            (request, payload)
        };
        let existing = txn.query_row(
            "SELECT id, request, resumed_from FROM runs WHERE case_id = ?1 AND request_key = ?2",
            params![case_id, key], |row| Ok((row.get::<_, Uuid>(0)?, row.get::<_, String>(1)?, row.get::<_, Option<Uuid>>(2)?)),
        ).optional()?;
        if let Some((id, old_payload, old_parent)) = existing {
            if old_payload != payload || old_parent != previous {
                return Err(Error::Conflict(
                    "Mã chống gửi trùng đã được dùng cho yêu cầu khác.",
                ));
            }
            return Ok((find_run(&txn, case_id, id)?, false));
        }

        let run = queue_run(self, &txn, &request, &payload, previous, key)?;
        touch_case(&txn, case_id, &now())?;
        txn.commit()?;
        Ok((run, true))
    }

    async fn drive_run(&self, case_id: Uuid, id: Uuid) -> Result<()> {
        let mut changes = self.0.run_changes.subscribe();
        let mut id = id;
        loop {
            changes.borrow_and_update();
            let claim = self
                .blocking(move |studio| studio.claim_run(case_id, id))
                .await?;
            match claim {
                Claim::Ready(work) => {
                    self.notify_runs();
                    let (status, code) = self.run_cli(*work).await.unwrap_or_else(|error| {
                        eprintln!(
                            "Lượt chạy gặp lỗi: {}",
                            self.0.redaction.mask(&error.to_string())
                        );
                        (RunStatus::Failed, None)
                    });
                    let next = self
                        .blocking(move |studio| studio.finish_run(case_id, id, status, code))
                        .await?;
                    self.notify_runs();
                    // A finished workflow step hands over to the next one in this same task.
                    match next {
                        Some(next) => id = next,
                        None => return Ok(()),
                    }
                }
                Claim::Wait => changes
                    .changed()
                    .await
                    .map_err(|error| Error::Internal(error.into()))?,
                Claim::Finished => return Ok(()),
            };
        }
    }

    fn claim_run(&self, case_id: Uuid, id: Uuid) -> Result<Claim> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let run = find_run(&txn, case_id, id)?;
        if run.status != RunStatus::Queued {
            return Ok(Claim::Finished);
        }
        let active: bool = txn.query_row(
            "SELECT EXISTS(SELECT 1 FROM runs WHERE case_id = ?1 AND status IN ('running', 'cancel_requested'))",
            [case_id], |row| row.get(0),
        )?;
        if active || run.queue_position != Some(1) {
            return Ok(Claim::Wait);
        }
        let request: String =
            txn.query_row("SELECT request FROM runs WHERE id = ?1", [id], |row| {
                row.get(0)
            })?;
        let mut request: RunRequest = serde_json::from_str(&request)?;
        let mut context = Vec::new();
        if request.answers.is_some() {
            request.goal = conversation::turn_goal(&txn, case_id)?;
            context = conversation::snapshot(&txn, case_id)?;
        } else if let Some(task) = request.task {
            (request.goal, context) = workflow::prepare(&txn, case_id, id, task)?;
        } else if request.learn {
            (request.goal, context) = lessons::prepare(&txn, case_id, run.agent_id)?;
        }
        let work = RunWork {
            id,
            request,
            context,
            agent: find_agent(&txn, case_id, run.agent_id, Some(run.persona_version))?,
            inputs: list_inputs(&txn, case_id)?,
            lessons: lessons::approved(&txn, run.agent_id)?,
        };
        txn.execute(
            "UPDATE runs SET status = 'running', started_at = ?1 WHERE id = ?2",
            params![now(), id],
        )?;
        txn.commit()?;
        Ok(Claim::Ready(Box::new(work)))
    }

    fn finish_run(
        &self,
        case_id: Uuid,
        id: Uuid,
        status: RunStatus,
        code: Option<i32>,
    ) -> Result<Option<Uuid>> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let process = txn.query_row(
            "SELECT process_pid, process_start FROM runs WHERE id = ?1 AND process_boot = ?2 AND process_pid IS NOT NULL",
            params![id, self.0.boot_id], read_process,
        ).optional()?;
        if let Some(process) = process {
            process.stop_remaining()?;
        }
        let run = find_run(&txn, case_id, id)?;
        let (turn, step, learn): (bool, Option<String>, bool) = txn.query_row(
            "SELECT message_id IS NOT NULL, step, lessons FROM runs WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let task = step.as_deref().and_then(Task::from_name);
        let (mut status, mut problem) = (status, None);
        // A run the owner asked to stop keeps nothing, even if the CLI finished it.
        let kept = run.status == RunStatus::Running;
        if kept && status == RunStatus::Succeeded {
            let checked = match task {
                _ if turn => self.record_reply(&txn, case_id, id)?,
                Some(task) => self.record_output(&txn, case_id, id, task)?,
                None if learn => self.record_lessons(&txn, case_id, id, run.agent_id)?,
                None => Ok(()),
            };
            if let Err(reason) = checked {
                status = RunStatus::Failed;
                problem = Some(reason);
            }
        }
        let date = now();
        txn.execute(
            "UPDATE runs SET status = CASE WHEN status = 'cancel_requested' THEN 'cancelled' ELSE ?1 END,
                exit_code = ?2, finished_at = ?3, problem = ?5, process_pid = NULL, process_start = NULL, process_boot = NULL
             WHERE id = ?4 AND status IN ('running', 'cancel_requested')",
            params![status.as_str(), code, date, id, problem],
        )?;
        touch_case(&txn, case_id, &date)?;
        let next = match task {
            Some(task) if kept && status == RunStatus::Succeeded => {
                workflow::continue_after(self, &txn, case_id, id, task)?
            }
            _ => None,
        };
        txn.commit()?;
        Ok(next)
    }

    pub(crate) fn cancel_run(&self, case_id: Uuid, id: Uuid) -> Result<RunSummary> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        let run = find_run(&txn, case_id, id)?;
        let changed = match run.status {
            RunStatus::Queued => txn.execute(
                "UPDATE runs SET status = 'cancelled', finished_at = ?1 WHERE id = ?2",
                params![now(), id],
            )?,
            RunStatus::Running => txn.execute(
                "UPDATE runs SET status = 'cancel_requested' WHERE id = ?1",
                [id],
            )?,
            _ => 0,
        };
        let run = find_run(&txn, case_id, id)?;
        txn.commit()?;
        if changed > 0 {
            self.notify_runs();
        }
        Ok(run)
    }

    pub(crate) async fn wait_cancellation(&self, case_id: Uuid, id: Uuid) -> Result<()> {
        let mut changes = self.0.run_changes.subscribe();
        loop {
            changes.borrow_and_update();
            let status = self
                .blocking(move |studio| Ok(studio.run(case_id, id)?.status))
                .await?;
            if status == RunStatus::CancelRequested {
                return Ok(());
            }
            changes
                .changed()
                .await
                .map_err(|error| Error::Internal(error.into()))?;
        }
    }

    pub(crate) fn record_process(&self, id: Uuid, process: &ProcessIdentity) -> Result<bool> {
        let changed = self.db()?.execute(
            "UPDATE runs SET process_pid = ?1, process_start = ?2, process_boot = ?3
             WHERE id = ?4 AND server_id = ?5 AND status = 'running'",
            params![
                process.pid,
                process.start,
                self.0.boot_id,
                id,
                self.0.instance_id
            ],
        )?;
        Ok(changed == 1)
    }

    pub(crate) fn recover_runs(&self, db: &Connection) -> Result<()> {
        let mut stmt = db.prepare(
            "SELECT process_pid, process_start FROM runs
             WHERE status IN ('running', 'cancel_requested') AND process_boot = ?1 AND process_pid IS NOT NULL",
        )?;
        let rows = stmt.query_map([self.0.boot_id], read_process)?;
        for row in rows {
            row?.stop_remaining()?;
        }
        db.execute(
            "UPDATE runs SET status = 'interrupted', finished_at = ?1, process_pid = NULL,
                process_start = NULL, process_boot = NULL WHERE status IN ('queued', 'running', 'cancel_requested')",
            [now()],
        )?;
        Ok(())
    }

    pub(crate) fn run(&self, case_id: Uuid, id: Uuid) -> Result<RunSummary> {
        find_run(&self.db()?, case_id, id)
    }

    pub(crate) fn runs(&self, case_id: Uuid) -> Result<Vec<RunSummary>> {
        let db = self.db()?;
        require_case(&db, case_id)?;
        let sql =
            format!("SELECT {RUN_FIELDS} FROM runs r WHERE r.case_id = ?1 ORDER BY r.ordinal DESC");
        let mut stmt = db.prepare(&sql)?;
        let runs = stmt.query_map([case_id], read_run)?;
        Ok(runs.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn run_events(
        &self,
        case: Uuid,
        id: Uuid,
        after: i64,
    ) -> Result<(RunSummary, Vec<crate::logs::LogItem>)> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        let run = find_run(&txn, case, id)?;
        let logs = crate::logs::read_logs(&txn, id, after)?;
        txn.commit()?;
        Ok((run, logs))
    }

    pub(crate) fn notify_runs(&self) {
        self.0
            .run_changes
            .send_modify(|sequence| *sequence = sequence.wrapping_add(1));
        self.notify_events();
    }

    pub(crate) fn notify_events(&self) {
        self.0
            .event_changes
            .send_modify(|sequence| *sequence = sequence.wrapping_add(1));
    }
}

/// Inserts a queued run inside the caller's transaction.
pub(crate) fn queue_run(
    studio: &Studio,
    db: &Connection,
    request: &RunRequest,
    payload: &str,
    previous: Option<Uuid>,
    key: &str,
) -> Result<RunSummary> {
    if let Some(message) = request.answers {
        conversation::require_answerable(db, request.case_id, message)?;
    }
    if let Some(task) = request.task {
        workflow::require_runnable(db, request.case_id, task)?;
    }
    if request.learn {
        lessons::require_learnable(db, request.case_id, request.agent_id)?;
    }
    let agent = find_agent(db, request.case_id, request.agent_id, None)?;
    let id = Uuid::new_v4();
    db.execute(
        "INSERT INTO runs (id, case_id, agent_id, persona_version, request, request_key,
                           resumed_from, status, queued_at, server_id, message_id, step, lessons)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'queued', ?8, ?9, ?10, ?11, ?12)",
        params![
            id,
            request.case_id,
            agent.id,
            agent.version,
            payload,
            key,
            previous,
            now(),
            studio.0.instance_id,
            request.answers,
            request.task.map(Task::name),
            request.learn
        ],
    )?;
    find_run(db, request.case_id, id)
}

pub(crate) fn find_run(db: &Connection, case_id: Uuid, id: Uuid) -> Result<RunSummary> {
    let sql = format!("SELECT {RUN_FIELDS} FROM runs r WHERE r.case_id = ?1 AND r.id = ?2");
    db.query_row(&sql, params![case_id, id], read_run)
        .optional()?
        .ok_or(Error::NotFound)
}

fn read_run(row: &Row<'_>) -> rusqlite::Result<RunSummary> {
    let status: String = row.get(4)?;
    let status =
        RunStatus::deserialize(StrDeserializer::<DecodeError>::new(&status)).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
    Ok(RunSummary {
        id: row.get(0)?,
        case_id: row.get(1)?,
        agent_id: row.get(2)?,
        persona_version: row.get(3)?,
        status,
        exit_code: row.get(5)?,
        queued_at: row.get(6)?,
        started_at: row.get(7)?,
        finished_at: row.get(8)?,
        resumed_from: row.get(9)?,
        queue_position: row.get(10)?,
        problem: row.get(11)?,
        step: row.get(12)?,
        engine: row.get(13)?,
        model: row.get(14)?,
        lessons: row.get(15)?,
    })
}

fn validate_request(request: &RunRequest) -> Result<()> {
    if request.output_files.is_empty()
        || request.output_files.len() > 16
        || request.goal.trim().is_empty()
        || request.goal.len() > 32768
        || request.goal.contains('\0')
    {
        return Err(Error::invalid(
            "Lượt chạy cần chỉ dẫn hợp lệ và từ 1 đến 16 tệp đầu ra.",
        ));
    }
    let mut names = std::collections::HashSet::new();
    for name in &request.output_files {
        validate_name(name)?;
        if name.contains('|') || name.trim() != name || !names.insert(name) {
            return Err(Error::invalid(
                "Tên tệp đầu ra phải khác nhau và không chứa dấu phân cách.",
            ));
        }
    }
    Ok(())
}

fn read_process(row: &Row<'_>) -> rusqlite::Result<ProcessIdentity> {
    Ok(ProcessIdentity {
        pid: row.get(0)?,
        start: row.get(1)?,
    })
}
