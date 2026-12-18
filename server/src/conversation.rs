//! The multi-turn conversation with the intake agent. Studio owns the history: every turn is one
//! `agent-ctl run` that reads a snapshot of it and writes a reply plus the requirement summary.

use std::{fmt::Write as _, path::PathBuf};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior::Immediate, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Studio,
    error::{Error, Result},
    files::{open_dir, read_text_at},
    model::clean_text,
    requirements::{self, Author, Requirement, SECTIONS},
    runs::{RunRequest, RunSummary, find_run, queue_run},
    store::{find_input, now, require_case, touch_case},
};

const REPLY_FILE: &str = "tra-loi.md";
const SUMMARY_FILE: &str = "yeu-cau.md";
const HISTORY_FILE: &str = "hoi-thoai.md";
const CURRENT_FILE: &str = "yeu-cau-hien-tai.md";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewMessage {
    pub text: String,
    /// Inputs already uploaded to the case that the owner sends with this message.
    #[serde(default)]
    pub attachments: Vec<Uuid>,
}

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct Attachment {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Message {
    pub id: Uuid,
    pub sender: String,
    pub text: String,
    pub attachments: Vec<Attachment>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Conversation {
    pub messages: Vec<Message>,
    /// The run answering the last owner message, until the reply is stored.
    pub turn: Option<RunSummary>,
    pub requirement: Option<Requirement>,
    pub confirmed_version: Option<u32>,
}

/// A file placed in the read-only snapshot folder of one run.
pub(crate) type ContextFile = (String, String);

pub(crate) fn context_dir(run_id: Uuid) -> PathBuf {
    PathBuf::from("conversation").join(run_id.to_string())
}

const MESSAGE_FIELDS: &str = "id, sender, text, attachments, created_at";

fn list_messages(db: &Connection, case_id: Uuid) -> Result<Vec<Message>> {
    let sql = format!("SELECT {MESSAGE_FIELDS} FROM messages WHERE case_id = ?1 ORDER BY ordinal");
    let mut stmt = db.prepare(&sql)?;
    let messages = stmt.query_map([case_id], read_message)?;
    Ok(messages.collect::<rusqlite::Result<_>>()?)
}

fn read_message(row: &Row<'_>) -> rusqlite::Result<Message> {
    let attachments: String = row.get(3)?;
    let attachments = serde_json::from_str(&attachments).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(Message {
        id: row.get(0)?,
        sender: row.get(1)?,
        text: row.get(2)?,
        attachments,
        created_at: row.get(4)?,
    })
}

/// The latest run of the last message, when that message still waits for a reply.
fn open_turn(db: &Connection, case_id: Uuid) -> Result<Option<RunSummary>> {
    let run: Option<Uuid> = db
        .query_row(
            "SELECT r.id FROM runs r
             WHERE r.message_id = (SELECT id FROM messages WHERE case_id = ?1
                                   ORDER BY ordinal DESC LIMIT 1)
             ORDER BY r.ordinal DESC LIMIT 1",
            [case_id],
            |row| row.get(0),
        )
        .optional()?;
    run.map(|id| find_run(db, case_id, id)).transpose()
}

pub(crate) fn require_no_pending_turn(db: &Connection, case_id: Uuid) -> Result<()> {
    if open_turn(db, case_id)?.is_some_and(|run| !run.status.is_finished()) {
        return Err(Error::Conflict(
            "Người tiếp nhận đang soạn. Hãy chờ hoặc dừng lượt này.",
        ));
    }
    Ok(())
}

/// A turn may only run for the newest message, once at a time.
pub(crate) fn require_answerable(db: &Connection, case_id: Uuid, message: Uuid) -> Result<()> {
    require_no_pending_turn(db, case_id)?;
    let newest: bool = db.query_row(
        "SELECT ?2 = (SELECT id FROM messages WHERE case_id = ?1 ORDER BY ordinal DESC LIMIT 1)",
        params![case_id, message],
        |row| row.get(0),
    )?;
    if !newest {
        return Err(Error::Conflict(
            "Hội thoại đã đi tiếp. Lượt cũ không chạy lại được.",
        ));
    }
    Ok(())
}

pub(crate) fn snapshot(db: &Connection, case_id: Uuid) -> Result<Vec<ContextFile>> {
    let mut history = String::from("# Hội thoại\n");
    for message in list_messages(db, case_id)? {
        let who = match message.sender.as_str() {
            "owner" => "Khách hàng",
            _ => "Người tiếp nhận",
        };
        let _ = write!(
            history,
            "\n## {who} ({})\n\n{}\n",
            message.created_at, message.text
        );
        for file in &message.attachments {
            let _ = writeln!(history, "\nĐính kèm: inputs/{}/{}", file.id, file.name);
        }
    }
    let mut files = vec![(HISTORY_FILE.to_owned(), history)];
    if let Some(latest) = requirements::latest(db, case_id)? {
        files.push((CURRENT_FILE.into(), latest.content));
    }
    Ok(files)
}

pub(crate) fn turn_goal(db: &Connection, case_id: Uuid) -> Result<String> {
    let sections = SECTIONS.map(|name| format!("## {name}")).join(", ");
    let next = requirements::highest_code(db, case_id)? + 1;
    Ok(format!(
        "Bạn là Người tiếp nhận, đang trò chuyện với khách hàng để làm rõ yêu cầu tư vấn.\n\
         Đọc {HISTORY_FILE} (và {CURRENT_FILE} nếu có) trong thư mục ảnh chụp ghi ở cuối, cùng \
         tài liệu trong inputs/. Trả lời tin nhắn cuối của khách hàng.\n\n\
         Quy tắc:\n\
         - Ghi nhận điều khách vừa chốt và trả lời thẳng vào nội dung. Không tự đoán, không bịa số liệu.\n\
         - Nếu thiếu thông tin làm đổi mục tiêu, phạm vi hoặc khiến việc đang bàn không thể đi tiếp, \
         hỏi tối đa một câu, tập trung vào quyết định quan trọng nhất. Nếu vẫn đi tiếp được, đừng hỏi. \
         Nếu khách muốn hoãn câu hỏi, tiếp tục ghi nhận theo ý khách.\n\
         - Ghi chi tiết có thể chốt sau vào Câu hỏi mở, không lặp lại trong lời nhắn. \
         Chọn kênh cụ thể, tài khoản hoặc số nhận thông báo và cách bàn giao mặc định \
         có thể để lại đến khi chốt luồng đó. Không hỏi thông tin liên hệ ở bước ghi nhận nhu cầu.\n\
         - {SUMMARY_FILE} là bản đầy đủ mới nhất, gồm đúng các mục theo thứ tự: {sections}.\n\
         - Mỗi yêu cầu là một dòng dạng `- YC-n: nội dung` trong mục Danh sách yêu cầu.\n\
         - Giữ nguyên mã đã có. Không dùng lại mã đã bỏ. Yêu cầu mới đánh số từ YC-{next}.\n\
         - Mục Câu hỏi mở ghi mỗi câu một dòng bắt đầu bằng `- `; hết câu hỏi thì ghi `Không có`.\n\
         - {REPLY_FILE} chỉ chứa lời nhắn gửi khách hàng, ngắn gọn, tiếng Việt.",
    ))
}

impl Studio {
    pub(crate) fn conversation(&self, case_id: Uuid) -> Result<Conversation> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        require_case(&txn, case_id)?;
        Ok(Conversation {
            messages: list_messages(&txn, case_id)?,
            turn: open_turn(&txn, case_id)?,
            requirement: requirements::latest(&txn, case_id)?,
            confirmed_version: requirements::confirmed_version(&txn, case_id)?,
        })
    }

    /// Saves the owner's message and queues the reply turn in one transaction.
    pub(crate) async fn send_message(
        &self,
        case_id: Uuid,
        mut message: NewMessage,
        key: String,
    ) -> Result<RunSummary> {
        clean_text(&mut message.text, 8000, "Tin nhắn", true)?;
        if message.attachments.len() > 20 {
            return Err(Error::invalid("Mỗi tin nhắn đính kèm tối đa 20 tệp."));
        }
        self.start_run(case_id, move |studio| {
            studio.insert_message(case_id, message, &key)
        })
        .await
    }

    fn insert_message(
        &self,
        case_id: Uuid,
        message: NewMessage,
        key: &str,
    ) -> Result<(RunSummary, bool)> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        let attachments = message
            .attachments
            .iter()
            .map(|&id| {
                let input = find_input(&txn, case_id, id)?;
                Ok(Attachment {
                    id,
                    name: input.name,
                })
            })
            .collect::<Result<Vec<_>>>();

        // A repeated key answers with the run it created the first time.
        let repeated = txn
            .query_row(
                "SELECT id, text, attachments FROM messages
                 WHERE case_id = ?1 AND request_key = ?2",
                params![case_id, key],
                |row| {
                    Ok((
                        row.get::<_, Uuid>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?;
        if let Some((id, text, files)) = repeated {
            let files: Vec<Attachment> = serde_json::from_str(&files)?;
            let same =
                text == message.text && files.iter().map(|file| file.id).eq(message.attachments);
            if !same {
                return Err(Error::Conflict(
                    "Mã chống gửi trùng đã được dùng cho tin nhắn khác.",
                ));
            }
            let run: Uuid = txn.query_row(
                "SELECT id FROM runs WHERE message_id = ?1 ORDER BY ordinal LIMIT 1",
                [id],
                |row| row.get(0),
            )?;
            return Ok((find_run(&txn, case_id, run)?, false));
        }

        require_no_pending_turn(&txn, case_id)?;
        let id = Uuid::new_v4();
        let date = now();
        txn.execute(
            "INSERT INTO messages (id, case_id, sender, text, attachments, request_key, created_at)
             VALUES (?1, ?2, 'owner', ?3, ?4, ?5, ?6)",
            params![
                id,
                case_id,
                message.text,
                serde_json::to_string(&attachments?)?,
                key,
                date
            ],
        )?;
        let agent_id = txn.query_row(
            "SELECT id FROM agents WHERE case_id = ?1 AND slot = 'intake'",
            [case_id],
            |row| row.get(0),
        )?;
        let request = RunRequest {
            case_id,
            agent_id,
            goal: "Trả lời tin nhắn mới nhất và cập nhật bản yêu cầu.".into(),
            output_files: vec![REPLY_FILE.into(), SUMMARY_FILE.into()],
            answers: Some(id),
            task: None,
            learn: false,
        };
        let run = queue_run(
            self,
            &txn,
            &request,
            &serde_json::to_string(&request)?,
            None,
            &format!("turn:{id}"),
        )?;
        touch_case(&txn, case_id, &date)?;
        txn.commit()?;
        Ok((run, true))
    }

    /// Stores the reply of a successful turn. A badly formed output is returned as the reason
    /// the turn failed, and nothing is stored.
    pub(crate) fn record_reply(
        &self,
        db: &Connection,
        case_id: Uuid,
        run_id: Uuid,
    ) -> Result<std::result::Result<(), String>> {
        let workspace = open_dir(&self.workspace(case_id))?;
        let output = PathBuf::from("outputs").join(run_id.to_string());
        let (Ok(reply), Ok(summary)) = (
            read_text_at(&workspace, &output.join(REPLY_FILE)),
            read_text_at(&workspace, &output.join(SUMMARY_FILE)),
        ) else {
            return Ok(Err("Không đọc được câu trả lời của Người tiếp nhận.".into()));
        };
        if let Err(reason) = requirements::parse(&summary) {
            return Ok(Err(reason));
        }
        db.execute(
            "INSERT INTO messages (id, case_id, sender, text, attachments, created_at)
             VALUES (?1, ?2, 'intake', ?3, '[]', ?4)",
            params![Uuid::new_v4(), case_id, reply.trim(), now()],
        )?;
        requirements::add_version(db, case_id, Author::Intake, &summary)?;
        Ok(Ok(()))
    }
}
