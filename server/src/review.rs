//! The two judges of a written document: the reviewer agent, whose report only advises, and the
//! owner, who decides. Both judge one document version, so a newer version starts unjudged.

use std::{collections::HashMap, path::PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    error::Result,
    files::{open_dir, read_text_at},
    store::now,
    workflow::Step,
};

pub(crate) const REPORT_FILE: &str = "bao-cao.json";
const MAX_REPORT: usize = 256 * 1024;

struct Criterion {
    id: &'static str,
    title: &'static str,
    rule: &'static str,
}

const CRITERIA: [Criterion; 4] = [
    Criterion {
        id: "du_yeu_cau",
        title: "Đủ yêu cầu",
        rule: "mọi mã yêu cầu được trả lời thực chất, không chỉ nhắc tên.",
    },
    Criterion {
        id: "nhat_quan",
        title: "Không mâu thuẫn",
        rule: "không tự mâu thuẫn, không trái yêu cầu hay tài liệu của bước trước.",
    },
    Criterion {
        id: "khong_bia",
        title: "Không bịa số liệu",
        rule: "số liệu có nguồn, hoặc ghi «ước tính, chưa kiểm chứng».",
    },
    Criterion {
        id: "cau_hoi_mo",
        title: "Nêu câu hỏi mở",
        rule: "điểm chưa rõ nằm trong Câu hỏi mở, không tự đoán.",
    },
];

/// Asked only of documents that compare choices.
const TRADE_OFFS: Criterion = Criterion {
    id: "so_sanh",
    title: "So sánh được mất",
    rule: "các phương án khác nhau thật, nêu rõ được mất và đề xuất có lý do.",
};

/// Asked only of documents that describe source code.
const MATCHES_CODE: Criterion = Criterion {
    id: "khop_ma",
    title: "Khớp mã",
    rule: "nhận định về mã có sẵn đúng với tệp được dẫn trong inputs/; không có mã thì không dẫn \
           tệp.",
};

fn criteria(step: Step) -> impl Iterator<Item = &'static Criterion> {
    CRITERIA
        .iter()
        .chain(step.compares_choices().then_some(&TRADE_OFFS))
        .chain(step.describes_code().then_some(&MATCHES_CODE))
}

/// A document version put before the reviewer.
pub(crate) struct Target {
    pub document: i64,
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Finding {
    pub title: String,
    pub passed: bool,
    pub reason: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Assessment {
    pub criteria: Vec<Finding>,
    pub missing: Vec<String>,
    pub fixes: Vec<String>,
}

impl Assessment {
    /// Studio draws the conclusion, so a report cannot contradict its own findings.
    fn passed(&self) -> bool {
        self.missing.is_empty() && self.criteria.iter().all(|finding| finding.passed)
    }
}

/// A finished review of one document version.
#[derive(Debug, Serialize)]
pub(crate) struct Review {
    pub passed: bool,
    #[serde(flatten)]
    pub assessment: Assessment,
    /// The hash of the document the report is about.
    pub sha256: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Decision {
    pub verdict: String,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Accepted,
    Rejected,
    Revise,
}

impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Revise => "revise",
        }
    }
}

/// Where a document version stands. The owner's word outranks the reviewer's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Judgement {
    Accepted,
    Rejected,
    RevisionRequested,
    Reviewing,
    /// The reviewer run ended without a usable report.
    Unreviewed,
    Passed,
    Failed,
}

pub(crate) fn judgement(db: &Connection, document: i64) -> Result<Option<Judgement>> {
    if let Some(decision) = decision(db, document)? {
        return Ok(Some(match &*decision.verdict {
            "accepted" => Judgement::Accepted,
            "rejected" => Judgement::Rejected,
            _ => Judgement::RevisionRequested,
        }));
    }
    let latest = db
        .query_row(
            "SELECT r.passed, runs.status IN ('queued', 'running', 'cancel_requested')
             FROM reviews r JOIN runs ON runs.id = r.run_id
             WHERE r.document_ordinal = ?1 ORDER BY r.ordinal DESC LIMIT 1",
            [document],
            |row| Ok((row.get::<_, Option<bool>>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()?;
    Ok(latest.map(|latest| match latest {
        (Some(true), _) => Judgement::Passed,
        (Some(false), _) => Judgement::Failed,
        (None, true) => Judgement::Reviewing,
        (None, false) => Judgement::Unreviewed,
    }))
}

/// The newest finished review of a document version.
pub(crate) fn review(db: &Connection, document: i64) -> Result<Option<Review>> {
    let found = db
        .query_row(
            "SELECT passed, report, sha256, created_at FROM reviews
             WHERE document_ordinal = ?1 AND report IS NOT NULL ORDER BY ordinal DESC LIMIT 1",
            [document],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get::<_, String>(1)?,
                    row.get(2)?,
                    row.get(3)?,
                ))
            },
        )
        .optional()?;
    found
        .map(|(passed, report, sha256, created_at)| {
            Ok(Review {
                passed,
                assessment: serde_json::from_str(&report)?,
                sha256,
                created_at,
            })
        })
        .transpose()
}

/// The owner's latest word on a document version.
pub(crate) fn decision(db: &Connection, document: i64) -> Result<Option<Decision>> {
    Ok(db
        .query_row(
            "SELECT verdict, note, created_at FROM decisions
             WHERE document_ordinal = ?1 ORDER BY ordinal DESC LIMIT 1",
            [document],
            |row| {
                Ok(Decision {
                    verdict: row.get(0)?,
                    note: row.get(1)?,
                    created_at: row.get(2)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn decide(
    db: &Connection,
    document: i64,
    verdict: Verdict,
    note: Option<&str>,
) -> Result<()> {
    db.execute(
        "INSERT INTO decisions (document_ordinal, verdict, note, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![document, verdict.as_str(), note, now()],
    )?;
    Ok(())
}

/// What the owner or the reviewer wants changed in a document version, if anything.
pub(crate) fn feedback(db: &Connection, document: i64) -> Result<Option<String>> {
    if let Some(decision) = decision(db, document)?
        && let Some(note) = decision.note
    {
        return Ok(Some(format!("# Chủ dự án yêu cầu sửa\n\n{note}\n")));
    }
    Ok(review(db, document)?
        .filter(|review| !review.passed)
        .map(|review| {
            let Assessment {
                criteria,
                missing,
                fixes,
            } = review.assessment;
            let mut text = String::from("# Reviewer chưa đạt\n\n");
            for finding in criteria.iter().filter(|finding| !finding.passed) {
                text += &format!("- {}: {}\n", finding.title, finding.reason);
            }
            if !missing.is_empty() {
                text += &format!("- Yêu cầu chưa được trả lời: {}\n", missing.join(", "));
            }
            for fix in fixes {
                text += &format!("- Cần sửa: {fix}\n");
            }
            text
        }))
}

/// The goal of a reviewer run. `context` names the snapshot files it may read.
pub(crate) fn goal(targets: &[(Step, String)], context: &[&str], codes: &[&str]) -> String {
    // A criterion only some documents answer names them.
    let only = |criterion: &Criterion, applies: fn(Step) -> bool| {
        let steps: Vec<_> = targets
            .iter()
            .filter(|(step, _)| applies(*step))
            .map(|(step, _)| step.name())
            .collect();
        if steps.is_empty() {
            String::new()
        } else {
            format!(
                "- {}: {} (chỉ chấm cho {}): {}\n",
                criterion.id,
                criterion.title,
                steps.join(", "),
                criterion.rule
            )
        }
    };
    let trade_offs =
        only(&TRADE_OFFS, Step::compares_choices) + &only(&MATCHES_CODE, Step::describes_code);
    let judged = targets
        .iter()
        .map(|(step, file)| format!("{} ({file})", step.name()))
        .collect::<Vec<_>>()
        .join(", ");
    // The example names a step really judged, so that no team's reviewer copies a foreign one.
    let example = targets.first().map_or_else(
        || "analysis".to_owned(),
        |(step, _)| step.name().to_string(),
    );
    let rules = CRITERIA
        .iter()
        .map(|criterion| {
            format!(
                "- {}: {}: {}",
                criterion.id, criterion.title, criterion.rule
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Chấm tài liệu tư vấn cho khách hàng.\n\
         Đọc {context} trong thư mục ảnh chụp ghi ở cuối, cùng tài liệu trong inputs/.\n\
         Chỉ chấm: {judged}. Tệp khác chỉ để đối chiếu.\n\
         Mã yêu cầu đã xác nhận: {codes}.\n\n\
         Tiêu chí:\n{rules}\n\
         {trade_offs}\n\
         Quy tắc:\n\
         - {REPORT_FILE} chỉ chứa JSON đúng mẫu này, một phần tử cho mỗi tài liệu được chấm, \
         đủ mọi tiêu chí của nó:\n\
         {{\"reviews\":[{{\"step\":\"{example}\",\"criteria\":{{\"du_yeu_cau\":{{\"passed\":true,\
         \"reason\":\"...\"}}}},\"missing\":[\"YC-2\"],\"fixes\":[\"...\"]}}]}}\n\
         - step: đúng tên bước ghi trước dấu ngoặc ở «Chỉ chấm».\n\
         - Sơ đồ ```mermaid, nếu có, phải khớp với lời văn; lệch thì tính là mâu thuẫn.\n\
         - reason: một đến hai câu tiếng Việt. missing: mã yêu cầu chưa được trả lời. fixes: \
         chỗ cần sửa, cụ thể.\n\
         - Chỉ đánh không đạt khi có lỗi thật khiến chủ dự án hiểu sai hoặc quyết định sai; góp \
         ý nhỏ ghi vào fixes và vẫn cho đạt.\n\
         - Chỉ nhận xét, không sửa tài liệu.",
        context = context.join(", "),
        codes = codes.join(", "),
    )
}

/// Notes which document versions a reviewer run judges, before it starts.
pub(crate) fn open(db: &Connection, run_id: Uuid, targets: &[Target]) -> Result<()> {
    let date = now();
    for target in targets {
        db.execute(
            "INSERT INTO reviews (document_ordinal, run_id, sha256, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![target.document, run_id, sha256(&target.content), date],
        )?;
    }
    Ok(())
}

fn sha256(content: &str) -> String {
    Sha256::digest(content)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Stores the report of a successful reviewer run. An unusable report is returned as the reason
/// the run failed, and its documents stay unreviewed.
pub(crate) fn record(
    db: &Connection,
    workspace: PathBuf,
    run_id: Uuid,
) -> Result<std::result::Result<(), String>> {
    let output = PathBuf::from("outputs")
        .join(run_id.to_string())
        .join(REPORT_FILE);
    let Ok(text) = read_text_at(&open_dir(&workspace)?, &output) else {
        return Ok(Err("Không đọc được báo cáo của Reviewer.".into()));
    };
    let mut stmt = db.prepare(
        "SELECT r.ordinal, d.step FROM reviews r JOIN documents d ON d.ordinal = r.document_ordinal
         WHERE r.run_id = ?1",
    )?;
    let rows = stmt
        .query_map([run_id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let steps: Vec<_> = rows
        .iter()
        .filter_map(|(_, name)| Step::from_name(name))
        .collect();
    let assessments = match parse(&text, &steps) {
        Ok(assessments) => assessments,
        Err(reason) => return Ok(Err(format!("Báo cáo Reviewer sai định dạng: {reason}"))),
    };
    for ((row, _), assessment) in rows.iter().zip(assessments) {
        db.execute(
            "UPDATE reviews SET passed = ?1, report = ?2, created_at = ?3 WHERE ordinal = ?4",
            params![
                assessment.passed(),
                serde_json::to_string(&assessment)?,
                now(),
                row
            ],
        )?;
    }
    Ok(Ok(()))
}

/// One assessment per judged step, in the order of `steps`, with every criterion answered.
fn parse(text: &str, steps: &[Step]) -> std::result::Result<Vec<Assessment>, String> {
    #[derive(Deserialize)]
    struct Report {
        reviews: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        step: String,
        criteria: HashMap<String, Answer>,
        #[serde(default)]
        missing: Vec<String>,
        #[serde(default)]
        fixes: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Answer {
        passed: bool,
        reason: String,
    }

    if text.len() > MAX_REPORT {
        return Err("báo cáo quá dài.".into());
    }
    // Models sometimes wrap a JSON file in a code fence.
    let json = text
        .find('{')
        .zip(text.rfind('}'))
        .and_then(|(start, end)| text.get(start..=end))
        .ok_or("không có JSON.")?;
    let mut report: Report = serde_json::from_str(json).map_err(|error| error.to_string())?;
    steps
        .iter()
        .map(|&step| {
            let name = step.name();
            let index = report
                .reviews
                .iter()
                .position(|entry| entry.step == name)
                .ok_or_else(|| format!("thiếu phần chấm {name}."))?;
            let mut entry = report.reviews.swap_remove(index);
            let criteria = criteria(step)
                .map(|criterion| {
                    let answer = entry
                        .criteria
                        .remove(criterion.id)
                        .filter(|answer| !answer.reason.trim().is_empty())
                        .ok_or_else(|| format!("{name} thiếu tiêu chí {}.", criterion.id))?;
                    Ok(Finding {
                        title: criterion.title.into(),
                        passed: answer.passed,
                        reason: answer.reason,
                    })
                })
                .collect::<std::result::Result<_, String>>()?;
            Ok(Assessment {
                criteria,
                missing: entry.missing,
                fixes: entry.fixes,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(criteria: &[&str], missing: &str) -> String {
        let criteria = criteria
            .iter()
            .map(|id| format!(r#""{id}":{{"passed":true,"reason":"ổn"}}"#))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "```json\n{{\"reviews\":[{{\"step\":\"strategy\",\"criteria\":{{{criteria}}},\
             \"missing\":[{missing}]}}]}}\n```"
        )
    }

    #[test]
    fn a_report_answers_every_criterion_and_studio_draws_the_conclusion() {
        let all = [
            "du_yeu_cau",
            "nhat_quan",
            "khong_bia",
            "cau_hoi_mo",
            "so_sanh",
        ];
        let parsed = parse(&report(&all, ""), &[Step::STRATEGY]).unwrap();
        assert!(parsed[0].passed());
        let parsed = parse(&report(&all, "\"YC-2\""), &[Step::STRATEGY]).unwrap();
        assert!(!parsed[0].passed());
        let reason = parse(&report(&all[..4], ""), &[Step::STRATEGY]).unwrap_err();
        assert!(reason.contains("so_sanh"), "{reason}");
        let reason = parse(&report(&all, ""), &[Step::ANALYSIS]).unwrap_err();
        assert!(reason.contains("analysis"), "{reason}");
        assert!(parse("đạt hết", &[Step::STRATEGY]).is_err());
    }
}
