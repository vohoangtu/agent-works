//! The requirement summary (`yeu-cau.md`): its format and its versions.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior::Immediate, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Studio,
    conversation::require_no_pending_turn,
    error::{Error, Result},
    markdown::{find_section, section_title},
    store::{now, require_case, touch_case},
};

const ITEMS_SECTION: &str = "Danh sách yêu cầu";
const QUESTIONS_SECTION: &str = "Câu hỏi mở";
pub(crate) const SECTIONS: [&str; 6] = [
    "Bối cảnh",
    "Mục tiêu",
    ITEMS_SECTION,
    "Ràng buộc",
    "Ngoài phạm vi",
    QUESTIONS_SECTION,
];
pub(crate) const MAX_CONTENT: usize = 128 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Item {
    pub code: String,
    pub text: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Outline {
    pub items: Vec<Item>,
    pub open_questions: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Author {
    Owner,
    Intake,
}

#[derive(Debug, Serialize)]
pub(crate) struct Requirement {
    pub version: u32,
    pub author: Author,
    pub content: String,
    pub created_at: String,
    pub confirmed_at: Option<String>,
    pub items: Vec<Item>,
    pub open_questions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditRequirement {
    /// The version the owner started from; 0 when there is none yet.
    pub base_version: u32,
    pub content: String,
}

/// Checks the required sections and reads the `YC-n` list and open questions.
pub(crate) fn parse(content: &str) -> std::result::Result<Outline, String> {
    if content.len() > MAX_CONTENT || content.contains('\0') {
        return Err("Bản yêu cầu quá dài hoặc chứa ký tự không hợp lệ.".into());
    }
    let mut outline = Outline::default();
    let mut found = HashSet::new();
    let mut codes = HashSet::new();
    let mut section = None;
    // Set while indented lines still belong to the item above them.
    let mut in_item = false;
    for line in content.lines() {
        if let Some(title) = section_title(line) {
            section = find_section(&title, &SECTIONS);
            found.extend(section);
            in_item = false;
            continue;
        }
        let indented = line.starts_with([' ', '\t']);
        let text = strip_marker(line);
        match section {
            Some(ITEMS_SECTION) => match parse_item(&text) {
                Some(item) => {
                    if !codes.insert(item.code.clone()) {
                        return Err(format!("Mã {} bị dùng hai lần.", item.code));
                    }
                    outline.items.push(item);
                    in_item = true;
                }
                None if in_item && indented && !text.is_empty() => {
                    let item = outline.items.last_mut().expect("an item is open");
                    item.text.push(' ');
                    item.text.push_str(&text);
                }
                None => in_item = false,
            },
            Some(QUESTIONS_SECTION) if is_listed(line) && !is_none_marker(&text) => {
                outline.open_questions.push(text);
            }
            _ => {}
        }
    }
    match SECTIONS.into_iter().find(|name| !found.contains(name)) {
        Some(missing) => Err(format!("Bản yêu cầu thiếu mục \"## {missing}\".")),
        None => Ok(outline),
    }
}

fn is_listed(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("- ")
        || line.starts_with("* ")
        || line
            .split_once(". ")
            .is_some_and(|(number, _)| number.parse::<u32>().is_ok())
}

/// Removes list or heading markers and bold markup.
fn strip_marker(line: &str) -> String {
    let mut text = line.trim();
    if is_listed(text) {
        text = text.split_once(' ').map_or("", |(_, rest)| rest);
    }
    text.trim_start_matches('#')
        .replace("**", "")
        .trim()
        .to_owned()
}

fn parse_item(text: &str) -> Option<Item> {
    let rest = text.strip_prefix("YC-")?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let number: u32 = rest[..digits].parse().ok()?;
    let text = rest[digits..]
        .trim_start_matches([' ', ':', '.', '-', '–', '—'])
        .to_owned();
    Some(Item {
        code: format!("YC-{number}"),
        text,
    })
}

fn is_none_marker(text: &str) -> bool {
    let text = text.trim_matches(['.', '(', ')', ' ']).to_lowercase();
    matches!(text.as_str(), "" | "không" | "không có" | "chưa có")
}

pub(crate) fn highest_code(db: &Connection, case_id: Uuid) -> Result<u32> {
    let mut stmt = db.prepare("SELECT content FROM requirement_versions WHERE case_id = ?1")?;
    let mut highest = 0;
    for content in stmt.query_map([case_id], |row| row.get::<_, String>(0))? {
        let numbers = parse(&content?).unwrap_or_default().items;
        highest = numbers
            .iter()
            .filter_map(|item| item.code.strip_prefix("YC-")?.parse().ok())
            .fold(highest, u32::max);
    }
    Ok(highest)
}

const FIELDS: &str = "version, author, content, created_at, confirmed_at";

pub(crate) fn latest(db: &Connection, case_id: Uuid) -> Result<Option<Requirement>> {
    let sql = format!(
        "SELECT {FIELDS} FROM requirement_versions WHERE case_id = ?1 ORDER BY version DESC LIMIT 1"
    );
    Ok(db.query_row(&sql, [case_id], read_requirement).optional()?)
}

pub(crate) fn find(db: &Connection, case_id: Uuid, version: u32) -> Result<Requirement> {
    let sql =
        format!("SELECT {FIELDS} FROM requirement_versions WHERE case_id = ?1 AND version = ?2");
    db.query_row(&sql, params![case_id, version], read_requirement)
        .optional()?
        .ok_or(Error::NotFound)
}

pub(crate) fn confirmed_version(db: &Connection, case_id: Uuid) -> Result<Option<u32>> {
    Ok(db.query_row(
        "SELECT max(version) FROM requirement_versions
         WHERE case_id = ?1 AND confirmed_at IS NOT NULL",
        [case_id],
        |row| row.get(0),
    )?)
}

/// Stores `content` as a new version unless it equals the latest one.
pub(crate) fn add_version(
    db: &Connection,
    case_id: Uuid,
    author: Author,
    content: &str,
) -> Result<()> {
    let previous = latest(db, case_id)?;
    if previous
        .as_ref()
        .is_some_and(|previous| previous.content.trim() == content.trim())
    {
        return Ok(());
    }
    let author = match author {
        Author::Owner => "owner",
        Author::Intake => "intake",
    };
    db.execute(
        "INSERT INTO requirement_versions (case_id, version, author, content, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            case_id,
            previous.map_or(0, |previous| previous.version) + 1,
            author,
            content,
            now()
        ],
    )?;
    Ok(())
}

fn read_requirement(row: &Row<'_>) -> rusqlite::Result<Requirement> {
    let author = match row.get::<_, String>(1)?.as_str() {
        "owner" => Author::Owner,
        _ => Author::Intake,
    };
    let content: String = row.get(2)?;
    let outline = parse(&content).unwrap_or_default();
    Ok(Requirement {
        version: row.get(0)?,
        author,
        content,
        created_at: row.get(3)?,
        confirmed_at: row.get(4)?,
        items: outline.items,
        open_questions: outline.open_questions,
    })
}

impl Studio {
    /// Every version, newest first.
    pub(crate) fn requirements(&self, case_id: Uuid) -> Result<Vec<Requirement>> {
        let db = self.db()?;
        require_case(&db, case_id)?;
        let sql = format!(
            "SELECT {FIELDS} FROM requirement_versions WHERE case_id = ?1 ORDER BY version DESC"
        );
        let mut stmt = db.prepare(&sql)?;
        let versions = stmt.query_map([case_id], read_requirement)?;
        Ok(versions.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn edit_requirement(&self, case_id: Uuid, edit: EditRequirement) -> Result<()> {
        parse(&edit.content).map_err(Error::Invalid)?;
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        require_no_pending_turn(&txn, case_id)?;
        let current = latest(&txn, case_id)?.map_or(0, |latest| latest.version);
        if current != edit.base_version {
            return Err(Error::Conflict(
                "Bản yêu cầu đã đổi ở nơi khác. Hãy tải lại bản mới.",
            ));
        }
        add_version(&txn, case_id, Author::Owner, &edit.content)?;
        touch_case(&txn, case_id, &now())?;
        txn.commit()?;
        Ok(())
    }

    /// Freezes the latest version as the input of the later workflow steps.
    pub(crate) fn confirm_requirement(&self, case_id: Uuid, version: u32) -> Result<()> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        require_no_pending_turn(&txn, case_id)?;
        let latest = latest(&txn, case_id)?.ok_or(Error::NotFound)?;
        if latest.version != version {
            return Err(Error::Conflict(
                "Chỉ xác nhận được phiên bản mới nhất. Hãy tải lại.",
            ));
        }
        if latest.items.is_empty() {
            return Err(Error::invalid("Bản yêu cầu chưa có yêu cầu YC-n nào."));
        }
        let date = now();
        txn.execute(
            "UPDATE requirement_versions SET confirmed_at = coalesce(confirmed_at, ?1)
             WHERE case_id = ?2 AND version = ?3",
            params![date, case_id, version],
        )?;
        touch_case(&txn, case_id, &date)?;
        txn.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(items: &str, questions: &str) -> String {
        format!(
            "# Bản tóm tắt\n## Bối cảnh\nQuán nhỏ.\n## Mục tiêu\nTăng khách.\n\
             ## Danh sách yêu cầu\n{items}\n## Ràng buộc\n- Ít vốn\n\
             ## Ngoài phạm vi\nKhông có\n## Câu hỏi mở\n{questions}\n"
        )
    }

    #[test]
    fn reads_codes_in_the_usual_markdown_shapes() {
        let outline = parse(&document(
            "- **YC-1**: Đặt bàn\n  qua điện thoại\n- YC-2 - Giao hàng\n\n### YC-3. Thẻ tích điểm\n**YC-4:** Báo cáo",
            "- Ngân sách bao nhiêu?\n- Không có",
        ))
        .unwrap();
        let items: Vec<_> = outline
            .items
            .iter()
            .map(|item| (item.code.as_str(), item.text.as_str()))
            .collect();
        assert_eq!(
            items,
            [
                ("YC-1", "Đặt bàn qua điện thoại"),
                ("YC-2", "Giao hàng"),
                ("YC-3", "Thẻ tích điểm"),
                ("YC-4", "Báo cáo"),
            ]
        );
        assert_eq!(outline.open_questions, ["Ngân sách bao nhiêu?"]);
    }

    #[test]
    fn rejects_missing_sections_and_repeated_codes() {
        let missing = parse("## Bối cảnh\nChỉ có một mục").unwrap_err();
        assert!(missing.contains("Mục tiêu"), "{missing}");
        let repeated = parse(&document("- YC-1: A\n- YC-1: B", "")).unwrap_err();
        assert!(repeated.contains("YC-1"), "{repeated}");
    }
}
