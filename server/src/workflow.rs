//! The document steps that follow a confirmed requirement, and the reviewer run that judges
//! them. Studio runs one `agent-ctl run` at a time, in the order of the case's workflow. A
//! step's state is derived from its runs, documents and judgements, so there is no stored
//! status to drift out of sync.

use std::{collections::HashSet, path::PathBuf, sync::OnceLock};

use regex::Regex;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior::Immediate, params};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use uuid::Uuid;

use crate::{
    Studio,
    conversation::ContextFile,
    error::{Error, Result},
    files::{open_dir, read_text_at},
    lessons,
    markdown::{find_section, section_title},
    model::clean_text,
    requirements,
    review::{self, Decision, Judgement, REPORT_FILE, Review, Target, Verdict},
    runs::{RunRequest, RunStatus, RunSummary, find_run, queue_run},
    store::{find_agent, now, require_case, touch_case},
    teams::Team,
};

/// A document template Studio knows how to write (CN-20).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Analysis,
    Strategy,
    /// Market research, written by Marketing and Social (CN-57).
    Market,
    /// A campaign plan comparing 2 to 3 directions (Marketing).
    Campaign,
    /// A channel and content plan (Social).
    Channel,
    Backlog,
    Architecture,
    Design,
    Plan,
}

/// A document step of a case's workflow: its template, and which of the case's steps with
/// that template it is. The first is named after the template (`analysis`), later ones carry
/// their number (`analysis-2`), so documents and runs written before keep their step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Step {
    kind: Kind,
    n: u16,
}

/// What one run of the workflow does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Writes the document of a step.
    Write(Step),
    /// Has the reviewer agent judge the documents that no report covers yet.
    Review,
}

const REVIEW: &str = "review";
/// The most steps of one template a case may ever number.
const MAX_STEP_NUMBER: u16 = 99;

/// What a step must write. A new kind of document is a new template.
struct Template {
    /// The step name of the first step with this template.
    name: &'static str,
    title: &'static str,
    /// The document file name without `.md`.
    stem: &'static str,
    sections: &'static [&'static str],
    /// The section that must compare 2 to 3 choices, each under its own `### ` heading.
    choices: Option<&'static str>,
    /// The guidance asks for Mermaid flowcharts, which are then checked.
    diagrams: bool,
    /// The document describes source code, so the reviewer checks it against the files.
    code: bool,
    guidance: &'static str,
}

impl Template {
    /// The template's sections with the owner's extra ones (CN-20) before the closing two,
    /// Truy vết YC and Câu hỏi mở.
    fn sections_with<'a>(&'a self, extra: &'a [String]) -> Vec<&'a str> {
        let (body, tail) = self.sections.split_at(self.sections.len() - 2);
        body.iter()
            .copied()
            .chain(extra.iter().map(String::as_str))
            .chain(tail.iter().copied())
            .collect()
    }
}

const TRACE: &str = "Truy vết YC";
const QUESTIONS: &str = "Câu hỏi mở";
const CHOICES: &str = "Các phương án";

const ANALYSIS: Template = Template {
    name: "analysis",
    title: "Phân tích nghiệp vụ",
    stem: "phan-tich",
    sections: &[
        "Bối cảnh và mục tiêu",
        "Tác nhân",
        "Quy trình hiện tại",
        "Quy trình mong muốn",
        "Quy tắc nghiệp vụ",
        "Dữ liệu chính",
        "Ca sử dụng",
        TRACE,
        QUESTIONS,
    ],
    choices: None,
    diagrams: true,
    code: false,
    guidance: "So sánh quy trình hiện tại với quy trình mong muốn. Mục Truy vết YC cho biết mỗi \
               mã được trả lời ở đâu. Trong Quy trình hiện tại và Quy trình mong muốn, sau lời \
               văn thêm một sơ đồ trong khối ```mermaid bắt đầu bằng `flowchart TD`, tối đa 15 ô, \
               nhãn ô đặt trong ngoặc kép như A[\"Nhận đơn\"], không dùng click hay %%{ }%%. \
               Chưa đủ thông tin thì bỏ sơ đồ, không bịa bước.",
};

const STRATEGY: Template = Template {
    name: "strategy",
    title: "Phương án chiến lược",
    stem: "phuong-an",
    sections: &[
        "Tóm tắt vấn đề",
        CHOICES,
        "Bảng so sánh",
        "Đề xuất và lý do",
        "Bước tiếp theo",
        TRACE,
        QUESTIONS,
    ],
    choices: Some(CHOICES),
    diagrams: false,
    code: false,
    guidance: "Mục Các phương án có 2 đến 3 phương án, mỗi phương án là một tiêu đề `### `, bên \
               trong nêu mô tả, lợi ích, hạn chế, rủi ro, nguồn lực bằng nhãn in đậm, không \
               dùng thêm tiêu đề `### `.",
};

const MARKET: Template = Template {
    name: "market",
    title: "Nghiên cứu thị trường",
    stem: "thi-truong",
    sections: &[
        "Bối cảnh và mục tiêu",
        "Khách hàng mục tiêu",
        "Đối thủ và điểm khác biệt",
        "Kênh tiếp cận",
        "Thông điệp chính",
        TRACE,
        QUESTIONS,
    ],
    choices: None,
    diagrams: false,
    code: false,
    guidance: "Mô tả khách hàng mục tiêu bằng nhu cầu, nỗi lo và nơi họ tìm thông tin. Số liệu \
               thị trường phải có nguồn, hoặc ghi «ước tính, chưa kiểm chứng».",
};

const CAMPAIGN: Template = Template {
    name: "campaign",
    title: "Kế hoạch chiến dịch",
    stem: "chien-dich",
    sections: &[
        "Mục tiêu và chỉ số",
        CHOICES,
        "Bảng so sánh",
        "Đề xuất và lý do",
        "Lịch triển khai",
        "Ngân sách và nguồn lực",
        "Đo lường và điều chỉnh",
        TRACE,
        QUESTIONS,
    ],
    choices: Some(CHOICES),
    diagrams: false,
    code: false,
    guidance: "Mục tiêu và chỉ số nêu con số đo được và thời hạn. Mục Các phương án có 2 đến 3 \
               hướng chiến dịch, mỗi hướng là một tiêu đề `### `, bên trong nêu kênh, thông \
               điệp, lợi ích, hạn chế, rủi ro, nguồn lực bằng nhãn in đậm, không dùng thêm \
               tiêu đề `### `.",
};

const CHANNEL: Template = Template {
    name: "channel",
    title: "Kế hoạch kênh và nội dung",
    stem: "kenh-noi-dung",
    sections: &[
        "Mục tiêu và chỉ số",
        "Kênh và định dạng",
        "Trụ cột nội dung",
        "Lịch đăng",
        "Trả lời bình luận và tin nhắn",
        "Đo lường và điều chỉnh",
        TRACE,
        QUESTIONS,
    ],
    choices: None,
    diagrams: false,
    code: false,
    guidance: "Lịch đăng là bảng theo tuần: ngày, kênh, định dạng, chủ đề. Mục Trả lời bình \
               luận và tin nhắn ghi loại nào được tự trả lời, loại nào chuyển cho chủ dự án và \
               trong bao lâu.",
};

/// What the two code-facing documents say about the code, whether or not there is any.
macro_rules! code_guidance {
    () => {
        "Nếu inputs/ có cây mã nguồn: đọc mã, bỏ qua target/, node_modules/, dist/, vendor/, \
         .git/; dẫn đường dẫn tệp cho mỗi nhận định về mã; tách rõ phần giữ, đổi, thêm. Nếu \
         không có mã nhưng nguồn mô tả hệ thống đang chạy: tả theo nguồn, dẫn nguồn, nói rõ \
         chưa đọc mã. Nếu không có cả hai: mục hiện trạng ghi «Chưa có mã nguồn: hệ thống làm \
         mới.», không bịa tên tệp. Không chép khóa, mật khẩu hay nội dung .env vào tài liệu."
    };
}

const BACKLOG: Template = Template {
    name: "backlog",
    title: "Backlog sản phẩm",
    stem: "backlog",
    sections: &[
        "Mục tiêu sản phẩm và người dùng",
        "Phạm vi bản đầu",
        "Backlog",
        "User story và tiêu chí chấp nhận",
        "Thứ tự phát hành",
        TRACE,
        QUESTIONS,
    ],
    choices: None,
    diagrams: false,
    code: false,
    guidance: "Mục Backlog là bảng: mã US-n, việc người dùng cần, mức ưu tiên (Phải, Nên, Có \
               thể), mã YC. Mỗi user story có tiêu chí chấp nhận kiểm được. Phạm vi bản đầu ghi \
               rõ trong và ngoài.",
};

const ARCHITECTURE: Template = Template {
    name: "architecture",
    title: "Kiến trúc giải pháp",
    stem: "kien-truc",
    sections: &[
        "Bối cảnh và ràng buộc",
        "Hiện trạng hệ thống",
        CHOICES,
        "Đề xuất và lý do",
        "Kiến trúc đề xuất",
        "Dữ liệu và tích hợp",
        "Yêu cầu phi chức năng",
        TRACE,
        QUESTIONS,
    ],
    choices: Some(CHOICES),
    diagrams: true,
    code: true,
    guidance: concat!(
        code_guidance!(),
        " Mục Các phương án có 2 đến 3 phương án, mỗi phương án một tiêu đề `### `, không dùng \
         thêm tiêu đề `### `. Mục Kiến trúc đề xuất thêm một sơ đồ trong khối ```mermaid bắt \
         đầu bằng `flowchart TD`, tối đa 15 ô, nhãn trong ngoặc kép, không dùng click hay \
         %%{ }%%."
    ),
};

const DESIGN: Template = Template {
    name: "design",
    title: "Thiết kế kỹ thuật",
    stem: "thiet-ke-ky-thuat",
    sections: &[
        "Hiện trạng mã",
        "Thành phần và trách nhiệm",
        "Giao diện và mô hình dữ liệu",
        "Chia việc",
        "Chiến lược kiểm thử",
        "Triển khai và quay lui",
        TRACE,
        QUESTIONS,
    ],
    choices: None,
    diagrams: false,
    code: true,
    guidance: concat!(
        code_guidance!(),
        " Mục Chia việc là bảng: việc, mã US, phụ thuộc, cỡ (S, M, L)."
    ),
};

const PLAN: Template = Template {
    name: "plan",
    title: "Kế hoạch dự án",
    stem: "ke-hoach-du-an",
    sections: &[
        "Phạm vi và mục tiêu",
        "Mốc và lịch",
        "Nguồn lực và vai trò",
        "Phụ thuộc",
        "Rủi ro và cách xử lý",
        "Cách theo dõi",
        TRACE,
        QUESTIONS,
    ],
    choices: None,
    diagrams: false,
    code: false,
    guidance: "Mốc dựa trên bảng Chia việc và Thứ tự phát hành. Ngày và công sức là ước tính thì \
               ghi «ước tính, chưa kiểm chứng».",
};

const CONFIRMED_FILE: &str = "yeu-cau-da-xac-nhan.md";
const FEEDBACK_FILE: &str = "nhan-xet.md";
const MAX_DOCUMENT: usize = 512 * 1024;
const MAX_DIAGRAM: usize = 4_000;
const MAX_NOTE: usize = 4_000;
const MAX_EXTRA_SECTIONS: usize = 8;
const MAX_SECTION_CHARS: usize = 80;
const MAX_TITLE_CHARS: usize = 80;
/// The most automatic fixes the owner may allow for one step (CN-26).
pub(crate) const MAX_FIXES: u32 = 5;
/// The most document steps of one workflow.
const MAX_STEPS: usize = 12;

impl Kind {
    const ALL: [Self; 9] = [
        Self::Analysis,
        Self::Strategy,
        Self::Market,
        Self::Campaign,
        Self::Channel,
        Self::Backlog,
        Self::Architecture,
        Self::Design,
        Self::Plan,
    ];

    fn template(self) -> &'static Template {
        match self {
            Self::Analysis => &ANALYSIS,
            Self::Strategy => &STRATEGY,
            Self::Market => &MARKET,
            Self::Campaign => &CAMPAIGN,
            Self::Channel => &CHANNEL,
            Self::Backlog => &BACKLOG,
            Self::Architecture => &ARCHITECTURE,
            Self::Design => &DESIGN,
            Self::Plan => &PLAN,
        }
    }
}

impl Step {
    pub const ANALYSIS: Self = Self::first(Kind::Analysis);
    pub const STRATEGY: Self = Self::first(Kind::Strategy);

    /// The first step of a template, which the role of the same slot writes by default.
    pub(crate) const fn first(kind: Kind) -> Self {
        Self { kind, n: 1 }
    }

    pub fn kind(self) -> Kind {
        self.kind
    }

    fn template(self) -> &'static Template {
        self.kind.template()
    }

    pub fn name(self) -> String {
        match self.n {
            1 => self.template().name.into(),
            n => format!("{}-{n}", self.template().name),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let (base, n) = match name.split_once('-') {
            Some((base, n)) => (
                base,
                n.parse()
                    .ok()
                    .filter(|n| (2..=MAX_STEP_NUMBER).contains(n))?,
            ),
            None => (name, 1),
        };
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| kind.template().name == base)?;
        let step = Self { kind, n };
        // Only the one spelling, so `analysis-02` is not a second name of `analysis-2`.
        (step.name() == name).then_some(step)
    }

    fn stem(self) -> String {
        match self.n {
            1 => self.template().stem.into(),
            n => format!("{}-{n}", self.template().stem),
        }
    }

    /// The document file the step writes.
    fn file(self) -> String {
        format!("{}.md", self.stem())
    }

    /// The snapshot name of the version being revised.
    fn previous(self) -> String {
        format!("{}-ban-truoc.md", self.stem())
    }

    pub(crate) fn compares_choices(self) -> bool {
        self.template().choices.is_some()
    }

    pub(crate) fn describes_code(self) -> bool {
        self.template().code
    }

    /// The template's title, which the step shows unless the owner named it.
    pub(crate) fn title(self) -> &'static str {
        self.template().title
    }
}

// A step is stored and sent as its name.
impl Serialize for Step {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::from_name(&name).ok_or_else(|| de::Error::custom("bước quy trình không hợp lệ"))
    }
}

impl Task {
    /// The name in `workflow_steps` and `runs.step`.
    pub(crate) fn name(self) -> String {
        match self {
            Self::Write(step) => step.name(),
            Self::Review => REVIEW.into(),
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            REVIEW => Some(Self::Review),
            _ => Step::from_name(name).map(Self::Write),
        }
    }

    pub(crate) fn output_file(self) -> String {
        match self {
            Self::Write(step) => step.file(),
            Self::Review => REPORT_FILE.into(),
        }
    }
}

// A task is stored as its step name, in run requests too.
impl Serialize for Task {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.name())
    }
}

impl<'de> Deserialize<'de> for Task {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::from_name(&name).ok_or_else(|| de::Error::custom("bước quy trình không hợp lệ"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StepStatus {
    Waiting,
    Queued,
    Running,
    /// Written and waiting for the reviewer.
    Done,
    InReview,
    /// The reviewer run gave no usable report.
    Unreviewed,
    Passed,
    ChangesRequested,
    Accepted,
    Rejected,
    /// The requirement or an earlier document changed after this step ran.
    Stale,
    NeedsUser,
    PausedQuota,
    Interrupted,
    Cancelled,
}

/// Where a whole case stands, as shown in the case list.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CaseStatus {
    Talking,
    NeedsYou,
    Working,
    Reviewing,
    Stale,
    Done,
    Rejected,
}

#[derive(Debug, Serialize)]
pub(crate) struct DocumentInfo {
    pub version: u32,
    pub requirement_version: u32,
    pub created_at: String,
    #[serde(skip)]
    ordinal: i64,
}

#[derive(Debug, Serialize)]
pub(crate) struct StepState {
    pub step: Step,
    pub kind: Kind,
    pub title: String,
    pub agent: String,
    pub engine: String,
    pub status: StepStatus,
    /// The steps whose documents this one reads.
    pub inputs: Vec<Step>,
    /// The latest run of this step.
    pub run: Option<RunSummary>,
    /// The latest document of this step.
    pub document: Option<DocumentInfo>,
    /// The reviewer's conclusion about that document, if it is up to date and has a report.
    pub report_passed: Option<bool>,
    /// The workflow waits at this step for the owner to read its fresh document.
    pub held: bool,
    /// The latest document still matches the confirmed requirement and the documents it read.
    #[serde(skip)]
    current: bool,
    #[serde(skip)]
    judgement: Option<Judgement>,
    #[serde(skip)]
    setting: StepSetting,
}

impl StepState {
    fn needs_writing(&self) -> bool {
        use StepStatus::*;
        matches!(
            self.status,
            Waiting | Stale | NeedsUser | ChangesRequested | PausedQuota | Interrupted | Cancelled
        )
    }

    fn awaits_review(&self) -> bool {
        self.current && matches!(self.judgement, None | Some(Judgement::Unreviewed))
    }
}

/// The reviewer's part of the workflow.
#[derive(Debug, Serialize)]
pub(crate) struct ReviewState {
    pub agent: String,
    pub engine: String,
    /// The latest reviewer run.
    pub run: Option<RunSummary>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Progress {
    pub confirmed_version: Option<u32>,
    pub steps: Vec<StepState>,
    pub review: Option<ReviewState>,
    /// Every document is up to date and nothing is running, so the owner may decide.
    pub decidable: bool,
    /// The owner accepted documents that have been replaced or are out of date since.
    pub decision_expired: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Document {
    pub version: u32,
    pub requirement_version: u32,
    pub content: String,
    pub created_at: String,
    /// The persona name of the agent that wrote this version, and its engine.
    pub author: String,
    pub engine: String,
    pub review: Option<Review>,
    pub decision: Option<Decision>,
}

/// The agent of one workflow step of the case.
fn step_agent(db: &Connection, case_id: Uuid, name: &str) -> Result<Option<Uuid>> {
    Ok(db
        .query_row(
            "SELECT agent_id FROM workflow_steps WHERE case_id = ?1 AND step = ?2",
            params![case_id, name],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

/// Whether the case's workflow has the reviewer's step.
pub(crate) fn has_reviewer(db: &Connection, case_id: Uuid) -> Result<bool> {
    Ok(step_agent(db, case_id, REVIEW)?.is_some())
}

/// The document steps of the case's workflow, in order, as the owner set them up.
fn case_steps(db: &Connection, case_id: Uuid) -> Result<Vec<StepSetting>> {
    let mut stmt = db.prepare(
        "SELECT step, agent_id, title, inputs, pause, sections, max_fixes FROM workflow_steps
         WHERE case_id = ?1 ORDER BY position",
    )?;
    let rows = stmt
        .query_map([case_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<Uuid>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, bool>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<u32>>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut steps: Vec<StepSetting> = Vec::new();
    for (name, agent, title, inputs, pause, sections, max_fixes) in rows {
        let (Some(step), Some(agent_id)) = (Step::from_name(&name), agent) else {
            continue;
        };
        // Stored by name; a step removed since is no longer read.
        let inputs = inputs
            .map(|inputs| -> Result<Vec<usize>> {
                let names: Vec<String> = serde_json::from_str(&inputs)?;
                Ok(names
                    .iter()
                    .filter_map(|name| steps.iter().position(|s| s.step == Step::from_name(name)))
                    .collect())
            })
            .transpose()?;
        steps.push(StepSetting {
            step: Some(step),
            kind: Some(step.kind),
            agent_id,
            title,
            inputs,
            pause,
            sections: serde_json::from_str(&sections)?,
            max_fixes,
        });
    }
    Ok(steps)
}

/// The positions of the earlier steps a step reads: those the owner chose, or all of them.
fn reads(setting: &StepSetting, index: usize) -> Vec<usize> {
    match &setting.inputs {
        Some(inputs) => inputs.iter().copied().filter(|&i| i < index).collect(),
        None => (0..index).collect(),
    }
}

fn latest_document(db: &Connection, case_id: Uuid, step: Step) -> Result<Option<DocumentInfo>> {
    Ok(db
        .query_row(
            "SELECT version, requirement_version, created_at, ordinal FROM documents
             WHERE case_id = ?1 AND step = ?2 ORDER BY version DESC LIMIT 1",
            params![case_id, step.name()],
            |row| {
                Ok(DocumentInfo {
                    version: row.get(0)?,
                    requirement_version: row.get(1)?,
                    created_at: row.get(2)?,
                    ordinal: row.get(3)?,
                })
            },
        )
        .optional()?)
}

fn content(db: &Connection, document: i64) -> Result<String> {
    Ok(db.query_row(
        "SELECT content FROM documents WHERE ordinal = ?1",
        [document],
        |row| row.get(0),
    )?)
}

fn latest_run(db: &Connection, case_id: Uuid, task: Task) -> Result<Option<RunSummary>> {
    let id: Option<Uuid> = db
        .query_row(
            "SELECT id FROM runs WHERE case_id = ?1 AND step = ?2 ORDER BY ordinal DESC LIMIT 1",
            params![case_id, task.name()],
            |row| row.get(0),
        )
        .optional()?;
    id.map(|id| find_run(db, case_id, id)).transpose()
}

/// A run of the workflow is queued or running.
fn is_busy(db: &Connection, case_id: Uuid) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM runs WHERE case_id = ?1 AND step IS NOT NULL
                       AND status IN ('queued', 'running', 'cancel_requested'))",
        [case_id],
        |row| row.get(0),
    )?)
}

fn status_of(
    run: Option<&RunSummary>,
    document: bool,
    current: bool,
    judgement: Option<Judgement>,
    busy: bool,
) -> StepStatus {
    match run.map(|run| run.status) {
        Some(RunStatus::Queued) => StepStatus::Queued,
        Some(RunStatus::Running | RunStatus::CancelRequested) => StepStatus::Running,
        Some(RunStatus::QuotaExhausted) => StepStatus::PausedQuota,
        Some(RunStatus::Interrupted) => StepStatus::Interrupted,
        Some(RunStatus::Cancelled) => StepStatus::Cancelled,
        Some(
            RunStatus::Failed
            | RunStatus::TimedOut
            | RunStatus::AuthOrQuota
            | RunStatus::NeedsLogin,
        ) => StepStatus::NeedsUser,
        Some(RunStatus::Succeeded) | None if !current => {
            if document {
                StepStatus::Stale
            } else {
                StepStatus::Waiting
            }
        }
        Some(RunStatus::Succeeded) | None => match judgement {
            None => StepStatus::Done,
            Some(Judgement::Reviewing) => StepStatus::InReview,
            Some(Judgement::Unreviewed) => StepStatus::Unreviewed,
            Some(Judgement::Passed) => StepStatus::Passed,
            // While the workflow runs a fix may still be coming; otherwise it is the owner's turn.
            Some(Judgement::Failed) if busy => StepStatus::ChangesRequested,
            Some(Judgement::Failed) => StepStatus::NeedsUser,
            Some(Judgement::RevisionRequested) => StepStatus::ChangesRequested,
            Some(Judgement::Accepted) => StepStatus::Accepted,
            Some(Judgement::Rejected) => StepStatus::Rejected,
        },
    }
}

/// Where each document step of the case stands, in workflow order.
pub(crate) fn step_statuses(db: &Connection, case_id: Uuid) -> Result<Vec<StepStatus>> {
    Ok(assess(db, case_id)?
        .into_iter()
        .map(|state| state.status)
        .collect())
}

fn assess(db: &Connection, case_id: Uuid) -> Result<Vec<StepState>> {
    let confirmed = requirements::confirmed_version(db, case_id)?;
    let busy = is_busy(db, case_id)?;
    let mut states: Vec<StepState> = Vec::new();
    for (index, setting) in case_steps(db, case_id)?.into_iter().enumerate() {
        let step = setting.step();
        let agent = find_agent(db, case_id, setting.agent_id, None)?;
        let run = latest_run(db, case_id, Task::Write(step))?;
        let document = latest_document(db, case_id, step)?;
        let inputs = reads(&setting, index);
        // Up to date: written for the confirmed requirement, after every document it reads,
        // and those are up to date too.
        let current = document.as_ref().is_some_and(|document| {
            confirmed == Some(document.requirement_version)
                && inputs.iter().all(|&input| {
                    let input = &states[input];
                    input.current
                        && input
                            .document
                            .as_ref()
                            .is_some_and(|read| read.ordinal < document.ordinal)
                })
        });
        let judgement = match &document {
            Some(document) => review::judgement(db, document.ordinal)?,
            None => None,
        };
        let report_passed = match &document {
            Some(document) if current => {
                review::review(db, document.ordinal)?.map(|review| review.passed)
            }
            _ => None,
        };
        states.push(StepState {
            step,
            kind: step.kind,
            title: setting.title(),
            agent: agent.persona.name,
            engine: agent.engine,
            status: status_of(run.as_ref(), document.is_some(), current, judgement, busy),
            inputs: inputs.iter().map(|&input| states[input].step).collect(),
            run,
            document,
            report_passed,
            held: false,
            current,
            judgement,
            setting,
        });
    }
    if !busy {
        for index in 0..states.len() {
            // Once the reviewer was asked, even in vain, the owner decides instead.
            let asked = states[index].judgement == Some(Judgement::Unreviewed);
            states[index].held =
                states[index].current && !asked && pauses_at(db, case_id, &states, index)?;
        }
    }
    Ok(states)
}

/// A pause holds a step only while it is fresh: no later step has been written and the reviewer
/// has never judged this one. Rewrites of a finished set therefore run through.
fn pauses_at(db: &Connection, case_id: Uuid, states: &[StepState], index: usize) -> Result<bool> {
    let state = &states[index];
    if !state.setting.pause
        || states[index + 1..]
            .iter()
            .any(|later| later.document.is_some())
    {
        return Ok(false);
    }
    let judged: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM reviews r
         JOIN documents d ON d.ordinal = r.document_ordinal
         WHERE d.case_id = ?1 AND d.step = ?2 AND r.passed IS NOT NULL)",
        params![case_id, state.step.name()],
        |row| row.get(0),
    )?;
    Ok(!judged)
}

/// A document the owner accepted, with what was said about each of its versions (CN-51).
pub(crate) struct Accepted {
    pub title: String,
    /// The document's file name, as the step writes it.
    pub file: String,
    pub content: String,
    /// The reviewer's or the owner's remarks, by version, oldest first.
    pub remarks: Vec<(u32, String)>,
}

/// The documents of the case that `agent_id` wrote and the owner accepted as they are now.
pub(crate) fn accepted_by(db: &Connection, case_id: Uuid, agent_id: Uuid) -> Result<Vec<Accepted>> {
    let mut found = Vec::new();
    for state in assess(db, case_id)? {
        let Some(document) = state.document.as_ref() else {
            continue;
        };
        if state.status != StepStatus::Accepted {
            continue;
        }
        let writer: Uuid = db.query_row(
            "SELECT r.agent_id FROM documents d JOIN runs r ON r.id = d.run_id
             WHERE d.ordinal = ?1",
            [document.ordinal],
            |row| row.get(0),
        )?;
        if writer != agent_id {
            continue;
        }
        let mut stmt = db.prepare(
            "SELECT ordinal, version FROM documents WHERE case_id = ?1 AND step = ?2
             ORDER BY version",
        )?;
        let versions = stmt
            .query_map(params![case_id, state.step.name()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, u32>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut remarks = Vec::new();
        for (ordinal, version) in versions {
            if let Some(text) = review::feedback(db, ordinal)? {
                remarks.push((version, text));
            }
        }
        found.push(Accepted {
            title: state.title.clone(),
            file: state.step.file(),
            content: content(db, document.ordinal)?,
            remarks,
        });
    }
    Ok(found)
}

pub(crate) fn case_status(db: &Connection, case_id: Uuid) -> Result<CaseStatus> {
    let active: Option<String> = db
        .query_row(
            "SELECT step FROM runs WHERE case_id = ?1 AND step IS NOT NULL
             AND status IN ('queued', 'running', 'cancel_requested') ORDER BY ordinal LIMIT 1",
            [case_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(task) = active {
        return Ok(if task == Task::Review.name() {
            CaseStatus::Reviewing
        } else {
            CaseStatus::Working
        });
    }
    if requirements::confirmed_version(db, case_id)?.is_none() {
        return Ok(CaseStatus::Talking);
    }
    let states = assess(db, case_id)?;
    let all = |status| !states.is_empty() && states.iter().all(|state| state.status == status);
    // A workflow of the conversation alone ends when the owner confirms the requirement.
    Ok(if states.is_empty() || all(StepStatus::Accepted) {
        CaseStatus::Done
    } else if all(StepStatus::Rejected) {
        CaseStatus::Rejected
    } else if states.iter().any(|state| state.status == StepStatus::Stale) {
        CaseStatus::Stale
    } else {
        // Everything else waits for the owner: to run, to fix or to decide.
        CaseStatus::NeedsYou
    })
}

fn all_current(states: &[StepState]) -> bool {
    !states.is_empty() && states.iter().all(|state| state.current)
}

fn require_quiet(db: &Connection, case_id: Uuid) -> Result<()> {
    if is_busy(db, case_id)? {
        return Err(Error::Conflict("Quy trình đang chạy."));
    }
    Ok(())
}

/// A task may start once the requirement is confirmed, nothing else of the workflow is running
/// and every document it builds on is up to date.
pub(crate) fn require_runnable(db: &Connection, case_id: Uuid, task: Task) -> Result<()> {
    require_quiet(db, case_id)?;
    if requirements::confirmed_version(db, case_id)?.is_none() {
        return Err(Error::Conflict("Hãy xác nhận bản yêu cầu trước khi chạy."));
    }
    let states = assess(db, case_id)?;
    match task {
        Task::Write(step) => {
            let state = states
                .iter()
                .find(|state| state.step == step)
                .ok_or(Error::NotFound)?;
            let ready = state
                .inputs
                .iter()
                .all(|input| states.iter().any(|s| s.step == *input && s.current));
            if !ready {
                return Err(Error::Conflict("Bước trước đó chưa xong."));
            }
        }
        Task::Review => {
            if !all_current(&states) || !states.iter().any(StepState::awaits_review) {
                return Err(Error::Conflict("Không có tài liệu nào đang chờ chấm."));
            }
        }
    }
    Ok(())
}

fn queue_task(
    studio: &Studio,
    db: &Connection,
    case_id: Uuid,
    task: Task,
    key: &str,
) -> Result<RunSummary> {
    let agent_id = step_agent(db, case_id, &task.name())?.ok_or(Error::NotFound)?;
    let request = RunRequest {
        case_id,
        agent_id,
        // Replaced when the run starts, with the sources that are current then.
        goal: task.name(),
        output_files: vec![task.output_file()],
        answers: None,
        task: Some(task),
        learn: false,
    };
    queue_run(
        studio,
        db,
        &request,
        &serde_json::to_string(&request)?,
        None,
        key,
    )
}

/// The goal of a workflow run and the read-only sources it works from.
pub(crate) fn prepare(
    db: &Connection,
    case_id: Uuid,
    run_id: Uuid,
    task: Task,
) -> Result<(String, Vec<ContextFile>)> {
    let version = requirements::confirmed_version(db, case_id)?.ok_or(Error::NotFound)?;
    let requirement = requirements::find(db, case_id, version)?;
    db.execute(
        "UPDATE runs SET requirement_version = ?1 WHERE id = ?2",
        params![version, run_id],
    )?;
    let codes: Vec<_> = requirement.items.iter().map(|item| &*item.code).collect();
    let mut sources = vec![(CONFIRMED_FILE.to_owned(), requirement.content.clone())];
    let states = assess(db, case_id)?;
    let goal = match task {
        Task::Write(step) => {
            let state = states
                .iter()
                .find(|state| state.step == step)
                .ok_or(Error::NotFound)?;
            for input in &state.inputs {
                let read = states.iter().find(|s| s.step == *input);
                if let Some(document) = read.and_then(|read| read.document.as_ref()) {
                    sources.push((input.file(), content(db, document.ordinal)?));
                }
            }
            let mut revising = false;
            if let Some(document) = &state.document
                && document.requirement_version == version
                && let Some(feedback) = review::feedback(db, document.ordinal)?
            {
                revising = true;
                sources.push((step.previous(), content(db, document.ordinal)?));
                sources.push((FEEDBACK_FILE.into(), feedback));
            }
            goal(&state.setting, &codes, revising)
        }
        Task::Review => {
            let mut targets = Vec::new();
            let mut judged = Vec::new();
            for state in &states {
                let Some(document) = state.document.as_ref().filter(|_| state.current) else {
                    continue;
                };
                let file = state.step.file();
                let content = content(db, document.ordinal)?;
                if state.awaits_review() {
                    judged.push((state.step, file.clone()));
                    targets.push(Target {
                        document: document.ordinal,
                        content: content.clone(),
                    });
                }
                sources.push((file, content));
            }
            review::open(db, run_id, &targets)?;
            let files: Vec<_> = sources.iter().map(|(file, _)| file.as_str()).collect();
            review::goal(&judged, &files, &codes)
        }
    };
    Ok((goal, sources))
}

fn goal(setting: &StepSetting, codes: &[&str], revising: bool) -> String {
    let step = setting.step();
    let template = step.template();
    let sections = template
        .sections_with(&setting.sections)
        .iter()
        .map(|name| format!("## {name}"))
        .collect::<Vec<_>>()
        .join(", ");
    let revision = if revising {
        format!(
            "\n- Đây là lần sửa: đọc {} và {FEEDBACK_FILE}, sửa hết các điểm được nêu, giữ \
             phần đã ổn.",
            step.previous()
        )
    } else {
        String::new()
    };
    format!(
        "Soạn tài liệu «{title}» ({kind}) cho khách hàng.\n\
         Đọc {CONFIRMED_FILE} và tài liệu của các bước trước (nếu có) trong thư mục ảnh chụp ghi \
         ở cuối, cùng tài liệu trong inputs/.\n\n\
         Quy tắc:\n\
         - {file} gồm đúng các mục theo thứ tự: {sections}.\n\
         - {guidance}\n\
         - Trả lời đủ mọi yêu cầu đã xác nhận: {codes}. Nhắc từng mã một, không viết gộp khoảng \
         như «YC-1 đến YC-5».\n\
         - Chỉ dùng thông tin trong các nguồn trên. Không bịa số liệu; ước tính thì ghi rõ \
         «ước tính, chưa kiểm chứng».\n\
         - Điểm chưa rõ ghi vào Câu hỏi mở, không dừng lại để hỏi.\n\
         - Viết tiếng Việt cho chủ dự án, gọn và dễ đọc. Tệp chỉ chứa tài liệu.{revision}",
        title = setting.title(),
        kind = template.title,
        file = step.file(),
        guidance = template.guidance,
        codes = codes.join(", "),
    )
}

/// The checks a document must pass before anyone reads it: required sections, the number of
/// choices and every confirmed `YC-n`.
fn check_document(
    template: &Template,
    extra: &[String],
    content: &str,
    codes: &[&str],
) -> std::result::Result<(), String> {
    let sections = template.sections_with(extra);
    static CODE: OnceLock<Regex> = OnceLock::new();
    let code = CODE.get_or_init(|| Regex::new(r"\bYC-\d+").expect("YC regex"));
    if content.len() > MAX_DOCUMENT {
        return Err("Tài liệu quá dài.".into());
    }
    let mut found = HashSet::new();
    let mut section = None;
    let mut choices = 0;
    for line in content.lines() {
        if let Some(title) = section_title(line) {
            section = find_section(&title, &sections);
            found.extend(section);
        } else if line.starts_with("### ") && section.is_some() && section == template.choices {
            choices += 1;
        }
    }
    if let Some(missing) = sections.iter().find(|name| !found.contains(*name)) {
        return Err(format!("Tài liệu thiếu mục \"## {missing}\"."));
    }
    if template.choices.is_some() && !(2..=3).contains(&choices) {
        return Err(format!("Cần 2 đến 3 phương án, tài liệu có {choices}."));
    }
    let mentioned: HashSet<_> = code
        .find_iter(content)
        .map(|found| found.as_str())
        .collect();
    let missing: Vec<_> = codes
        .iter()
        .copied()
        .filter(|code| !mentioned.contains(code))
        .collect();
    if !missing.is_empty() {
        return Err(format!("Tài liệu chưa nhắc tới: {}.", missing.join(", ")));
    }
    if template.diagrams {
        check_diagrams(content)?;
    }
    Ok(())
}

/// Every Mermaid block of such a document must be a closed, small flowchart with no settings or
/// click actions of its own: the web app draws what an agent wrote.
fn check_diagrams(content: &str) -> std::result::Result<(), String> {
    let mut lines = content.lines();
    while let Some(line) = lines.next() {
        let line = line.trim_start();
        let Some(mark) = ["```", "~~~"]
            .into_iter()
            .find(|mark| line.starts_with(mark))
        else {
            continue;
        };
        let info = line.trim_start_matches(&mark[..1]);
        let diagram = info.split_whitespace().next() == Some("mermaid");
        let fence = &line[..line.len() - info.len()];
        let mut body = Vec::new();
        let mut closed = false;
        for inner in lines.by_ref() {
            let end = inner.trim();
            if end.starts_with(fence) && end.trim_start_matches(&mark[..1]).is_empty() {
                closed = true;
                break;
            }
            body.push(inner.trim());
        }
        if !diagram {
            continue;
        }
        if !closed {
            return Err("Sơ đồ mermaid chưa đóng khối.".into());
        }
        let first = body.iter().find(|line| !line.is_empty());
        if !first.is_some_and(|line| {
            matches!(line.split_whitespace().next(), Some("flowchart" | "graph"))
        }) {
            return Err("Sơ đồ mermaid phải bắt đầu bằng flowchart hoặc graph.".into());
        }
        if body.iter().map(|line| line.len() + 1).sum::<usize>() > MAX_DIAGRAM {
            return Err("Sơ đồ mermaid quá dài.".into());
        }
        let acts = body
            .iter()
            .flat_map(|line| line.split(';'))
            .any(|statement| statement.split_whitespace().next() == Some("click"));
        if acts || body.iter().any(|line| line.contains("%%{")) {
            return Err("Sơ đồ mermaid không được có lệnh click hay chỉ thị %%{ }%%.".into());
        }
    }
    Ok(())
}

/// How often the reviewer has turned down a step's document since the owner last started the
/// workflow.
fn rejections(db: &Connection, case_id: Uuid, step: Step) -> Result<u32> {
    Ok(db.query_row(
        "SELECT count(*) FROM reviews r
         JOIN documents d ON d.ordinal = r.document_ordinal
         JOIN runs ON runs.id = r.run_id
         WHERE d.case_id = ?1 AND d.step = ?2 AND r.passed = 0 AND runs.ordinal >= coalesce(
             (SELECT max(ordinal) FROM runs WHERE case_id = ?1 AND request_key LIKE 'workflow:%'),
             0)",
        params![case_id, step.name()],
        |row| row.get(0),
    )?)
}

/// Queues what follows a successful run, unless the requirement changed meanwhile: the next
/// step that is out of date, then the reviewer, then a fix of what the reviewer turned down.
pub(crate) fn continue_after(
    studio: &Studio,
    db: &Connection,
    case_id: Uuid,
    run_id: Uuid,
    task: Task,
) -> Result<Option<Uuid>> {
    let used: Option<u32> = db.query_row(
        "SELECT requirement_version FROM runs WHERE id = ?1",
        [run_id],
        |row| row.get(0),
    )?;
    if used != requirements::confirmed_version(db, case_id)? {
        return Ok(None);
    }
    let states = assess(db, case_id)?;
    let next = match task {
        Task::Write(step) => {
            // The owner asked to look at this step's document before the workflow goes on.
            let paused = match states.iter().position(|state| state.step == step) {
                Some(index) => pauses_at(db, case_id, &states, index)?,
                None => false,
            };
            if paused {
                None
            } else if let Some(state) = states.iter().find(|state| !state.current) {
                Some(Task::Write(state.step))
            } else {
                let reviewer = states.iter().any(StepState::awaits_review);
                reviewer.then_some(Task::Review)
            }
        }
        Task::Review => {
            let failed = states
                .iter()
                .find(|state| state.current && state.judgement == Some(Judgement::Failed));
            match failed {
                Some(state) => {
                    let allowed = state
                        .setting
                        .max_fixes
                        .unwrap_or(studio.0.config.review_fixes);
                    (rejections(db, case_id, state.step)? <= allowed)
                        .then_some(Task::Write(state.step))
                }
                None => None,
            }
        }
    };
    next.map(|task| {
        queue_task(studio, db, case_id, task, &format!("next:{run_id}")).map(|run| run.id)
    })
    .transpose()
}

/// A document step as the owner set it up (CN-20, CN-26).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StepSetting {
    /// The step's name. A new step has none, and Studio numbers it.
    #[serde(default)]
    pub step: Option<Step>,
    /// The document template. Changing it makes the step a new one.
    #[serde(default)]
    pub kind: Option<Kind>,
    pub agent_id: Uuid,
    /// The owner's name for the step, instead of the template's.
    #[serde(default)]
    pub title: Option<String>,
    /// The positions of the earlier steps whose documents it reads; none set reads them all.
    #[serde(default)]
    pub inputs: Option<Vec<usize>>,
    /// Stop after this step and wait for the owner to press Chạy.
    #[serde(default)]
    pub pause: bool,
    /// Sections the document must have besides the template's own.
    #[serde(default)]
    pub sections: Vec<String>,
    /// How often the reviewer's no is fixed before the owner is asked; none set uses Studio's.
    #[serde(default)]
    pub max_fixes: Option<u32>,
}

impl StepSetting {
    /// The step of a stored setting, which always has its name.
    fn step(&self) -> Step {
        self.step.expect("a stored step has a name")
    }

    fn title(&self) -> String {
        self.title
            .clone()
            .unwrap_or_else(|| self.step().title().into())
    }
}

/// The new shape of a case's workflow (CN-20).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditWorkflow {
    pub steps: Vec<StepSetting>,
    pub reviewer_id: Uuid,
}

/// A document template Studio knows how to write, with the sections it always needs.
#[derive(Debug, Serialize)]
pub(crate) struct StepTemplate {
    kind: Kind,
    title: &'static str,
    sections: &'static [&'static str],
    choices: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub(crate) struct WorkflowView {
    intake_id: Option<Uuid>,
    pub(crate) steps: Vec<StepSetting>,
    pub(crate) reviewer_id: Option<Uuid>,
    catalog: Vec<StepTemplate>,
    /// The automatic fixes of a step that sets none (CN-26).
    default_fixes: u32,
    /// Nothing of the workflow is queued or running, so it may change.
    editable: bool,
}

/// What the case waits for the owner to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WaitingKind {
    /// Confirm the latest requirement.
    Confirm,
    /// Retry the intake reply that failed.
    Retry,
    /// Start or go on with the workflow.
    Run,
    /// Go on with a step that stopped before it finished.
    Resume,
    /// Look at a step that failed.
    Fix,
    /// Have the reviewer judge the documents.
    Review,
    /// Accept, ask for changes or drop the documents.
    Decide,
    /// Approve or reject the lessons agents proposed (CN-51).
    Lessons,
}

#[derive(Debug, Serialize)]
pub(crate) struct Waiting {
    pub kind: WaitingKind,
    pub step: Option<Step>,
    pub text: String,
}

impl Waiting {
    fn new(kind: WaitingKind, step: Option<Step>, text: String) -> Self {
        Self { kind, step, text }
    }
}

fn unfinished(status: RunStatus) -> bool {
    !matches!(
        status,
        RunStatus::Queued | RunStatus::Running | RunStatus::CancelRequested | RunStatus::Succeeded
    )
}

/// What the case waits for the owner to do, most urgent first (CN-55): the workflow, then the
/// lessons agents proposed.
pub(crate) fn waiting(db: &Connection, case_id: Uuid) -> Result<Vec<Waiting>> {
    let mut found = workflow_waiting(db, case_id)?;
    let lessons = lessons::proposed_count(db, case_id)?;
    if lessons > 0 {
        found.push(Waiting::new(
            WaitingKind::Lessons,
            None,
            format!("{lessons} bài học agent đề xuất chờ bạn duyệt."),
        ));
    }
    Ok(found)
}

/// What the workflow waits for the owner to do. Empty while Studio is working on it, or once
/// the owner has decided.
fn workflow_waiting(db: &Connection, case_id: Uuid) -> Result<Vec<Waiting>> {
    let mut found = Vec::new();
    let turn: Option<Uuid> = db
        .query_row(
            "SELECT id FROM runs WHERE case_id = ?1 AND message_id IS NOT NULL
             ORDER BY ordinal DESC LIMIT 1",
            [case_id],
            |row| row.get(0),
        )
        .optional()?;
    let turn = match turn {
        Some(id) => Some(find_run(db, case_id, id)?.status),
        None => None,
    };
    if turn.is_some_and(unfinished) {
        found.push(Waiting::new(
            WaitingKind::Retry,
            None,
            "Lượt trả lời của Người tiếp nhận chưa xong, cần bạn thử lại.".into(),
        ));
    }
    let talking = turn.is_some_and(|status| !status.is_finished());
    let confirmed = requirements::confirmed_version(db, case_id)?;
    if let Some(latest) = requirements::latest(db, case_id)?
        && !talking
        && latest.confirmed_at.is_none()
        && Some(latest.version) > confirmed
    {
        found.push(Waiting::new(
            WaitingKind::Confirm,
            None,
            format!("Bản yêu cầu v{} chờ bạn xác nhận.", latest.version),
        ));
    }
    if confirmed.is_none() || is_busy(db, case_id)? {
        return Ok(found);
    }
    let states = assess(db, case_id)?;
    for state in &states {
        let title = &state.title;
        let run_failed = state.run.as_ref().is_some_and(|run| unfinished(run.status));
        let (kind, text) = match state.status {
            StepStatus::PausedQuota => (
                WaitingKind::Resume,
                format!("«{title}» tạm dừng vì hết hạn mức. Bấm Chạy tiếp khi có lại."),
            ),
            StepStatus::Interrupted | StepStatus::Cancelled => (
                WaitingKind::Resume,
                format!("«{title}» đã dừng giữa chừng. Bấm Chạy tiếp."),
            ),
            StepStatus::NeedsUser if run_failed => (
                WaitingKind::Fix,
                format!("«{title}» chạy lỗi. Xem nhật ký rồi chạy lại."),
            ),
            StepStatus::Stale => (
                WaitingKind::Run,
                format!("«{title}» cần làm lại vì đầu vào đã đổi. Bấm Chạy."),
            ),
            StepStatus::Waiting => (
                WaitingKind::Run,
                format!("Chờ bạn bấm Chạy để làm «{title}»."),
            ),
            _ => continue,
        };
        found.push(Waiting::new(kind, Some(state.step), text));
        return Ok(found);
    }
    let decided = |status| states.iter().all(|state| state.status == status);
    if let Some(state) = states
        .iter()
        .find(|state| state.status == StepStatus::NeedsUser)
    {
        found.push(Waiting::new(
            WaitingKind::Decide,
            Some(state.step),
            format!(
                "Reviewer vẫn chấm «{}» chưa đạt sau các lần tự sửa. Chờ bạn quyết định.",
                state.title
            ),
        ));
    } else if states.iter().any(StepState::awaits_review) {
        found.push(Waiting::new(
            WaitingKind::Review,
            None,
            "Tài liệu chưa được Reviewer chấm. Bấm Cho Reviewer chấm.".into(),
        ));
    } else if all_current(&states)
        && !decided(StepStatus::Accepted)
        && !decided(StepStatus::Rejected)
    {
        found.push(Waiting::new(
            WaitingKind::Decide,
            None,
            "Tài liệu đã sẵn sàng, chờ bạn quyết định.".into(),
        ));
    }
    Ok(found)
}

/// Checks the owner's extra sections of a step: short single-line titles, none repeated and
/// none that the template's own headings would already match.
fn clean_sections(kind: Kind, sections: &mut [String]) -> Result<()> {
    if sections.len() > MAX_EXTRA_SECTIONS {
        return Err(Error::invalid(format!(
            "Mỗi bước thêm tối đa {MAX_EXTRA_SECTIONS} mục."
        )));
    }
    let template = kind.template();
    let mut taken: Vec<String> = template
        .sections
        .iter()
        .map(|name| name.to_lowercase())
        .collect();
    for section in sections {
        clean_text(section, MAX_SECTION_CHARS, "Tên mục", true)?;
        if section.starts_with('#') || section.chars().any(char::is_control) {
            return Err(Error::invalid(format!(
                "Tên mục «{section}» chỉ gồm một dòng chữ, không có dấu #."
            )));
        }
        let lower = section.to_lowercase();
        // Headings match by prefix, so neither title may begin the other.
        if taken
            .iter()
            .any(|name| name.starts_with(&lower) || lower.starts_with(name.as_str()))
        {
            return Err(Error::invalid(format!(
                "Mục «{section}» trùng hoặc lẫn với một mục đã có của mẫu «{}».",
                template.title
            )));
        }
        taken.push(lower);
    }
    Ok(())
}

/// Checks the document steps the owner set. None is fine: the workflow then ends when the
/// owner confirms the requirement. Each step reads only earlier steps.
pub(crate) fn check_settings(steps: &mut [StepSetting]) -> Result<()> {
    if steps.len() > MAX_STEPS {
        return Err(Error::invalid(format!(
            "Quy trình có tối đa {MAX_STEPS} bước viết tài liệu."
        )));
    }
    let mut seen = HashSet::new();
    for (index, setting) in steps.iter_mut().enumerate() {
        let kind = setting
            .kind
            .or(setting.step.map(Step::kind))
            .ok_or_else(|| Error::invalid("Mỗi bước cần một mẫu tài liệu đầu ra."))?;
        setting.kind = Some(kind);
        // A step that changes template writes a new kind of document, so it is a new step.
        setting.step = setting.step.filter(|step| step.kind == kind);
        if let Some(step) = setting.step
            && !seen.insert(step)
        {
            return Err(Error::invalid("Một bước chỉ được có một lần."));
        }
        if let Some(title) = &mut setting.title {
            clean_text(title, MAX_TITLE_CHARS, "Tên bước", false)?;
            if title.chars().any(char::is_control) {
                return Err(Error::invalid("Tên bước chỉ gồm một dòng chữ."));
            }
        }
        setting.title = setting
            .title
            .take()
            .filter(|title| !title.is_empty() && title != kind.template().title);
        if let Some(inputs) = &mut setting.inputs {
            if inputs.iter().any(|&input| input >= index) {
                return Err(Error::invalid(format!(
                    "Bước {} chỉ đọc được tài liệu của các bước trước nó.",
                    index + 1
                )));
            }
            inputs.sort_unstable();
            inputs.dedup();
        }
        if setting.max_fixes.is_some_and(|fixes| fixes > MAX_FIXES) {
            return Err(Error::invalid(format!(
                "Số lần tự sửa tối đa từ 0 đến {MAX_FIXES}."
            )));
        }
        clean_sections(kind, &mut setting.sections)?;
    }
    Ok(())
}

/// Names the new steps of a checked workflow with the lowest number of their template that
/// the case has never used, so a new step never inherits an old step's documents.
pub(crate) fn number_steps(
    db: &Connection,
    case_id: Uuid,
    steps: &mut [StepSetting],
) -> Result<()> {
    let mut used: HashSet<Step> = db
        .prepare(
            "SELECT step FROM documents WHERE case_id = ?1
             UNION SELECT step FROM runs WHERE case_id = ?1 AND step IS NOT NULL
             UNION SELECT step FROM workflow_steps WHERE case_id = ?1",
        )?
        .query_map([case_id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .iter()
        .filter_map(|name| Step::from_name(name))
        .chain(steps.iter().filter_map(|setting| setting.step))
        .collect();
    for setting in steps.iter_mut().filter(|setting| setting.step.is_none()) {
        let kind = setting.kind.expect("checked steps have a template");
        let step = (1..=MAX_STEP_NUMBER)
            .map(|n| Step { kind, n })
            .find(|step| !used.contains(step))
            .ok_or_else(|| Error::invalid("Hồ sơ đã dùng hết số bước của mẫu này."))?;
        used.insert(step);
        setting.step = Some(step);
    }
    Ok(())
}

/// The document steps of a new case of the team that starts from no saved workflow.
pub(crate) fn default_steps(team: &Team) -> impl Iterator<Item = Step> + use<> {
    team.steps.iter().map(|&kind| Step::first(kind))
}

/// Writes the whole workflow of a case: the conversation and the owner's confirmation first,
/// then the document steps in order, then the reviewer and the owner's decision. Every step
/// has its name by now.
pub(crate) fn write_steps(
    db: &Connection,
    case_id: Uuid,
    intake: Option<Uuid>,
    steps: &[StepSetting],
    reviewer: Uuid,
) -> Result<()> {
    db.execute("DELETE FROM workflow_steps WHERE case_id = ?1", [case_id])?;
    let insert =
        |position: usize, name: &str, agent: Option<Uuid>, setting: Option<&StepSetting>| {
            let inputs = setting
                .and_then(|setting| setting.inputs.as_ref())
                .map(|inputs| {
                    let names: Vec<_> = inputs.iter().map(|&i| steps[i].step().name()).collect();
                    serde_json::to_string(&names)
                })
                .transpose()?;
            db.execute(
                "INSERT INTO workflow_steps
                 (case_id, position, step, agent_id, pause, sections, title, inputs, max_fixes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    case_id,
                    position,
                    name,
                    agent,
                    setting.is_some_and(|setting| setting.pause),
                    serde_json::to_string(&setting.map_or(&[][..], |setting| &setting.sections))?,
                    setting.and_then(|setting| setting.title.as_deref()),
                    inputs,
                    setting.and_then(|setting| setting.max_fixes),
                ],
            )?;
            Result::Ok(())
        };
    insert(0, "conversation", intake, None)?;
    insert(1, "confirm_requirements", None, None)?;
    for (index, setting) in steps.iter().enumerate() {
        insert(
            index + 2,
            &setting.step().name(),
            Some(setting.agent_id),
            Some(setting),
        )?;
    }
    insert(steps.len() + 2, REVIEW, Some(reviewer), None)?;
    insert(steps.len() + 3, "decision", None, None)?;
    Ok(())
}

pub(crate) fn workflow_view(
    db: &Connection,
    case_id: Uuid,
    default_fixes: u32,
) -> Result<WorkflowView> {
    Ok(WorkflowView {
        intake_id: step_agent(db, case_id, "conversation")?,
        steps: case_steps(db, case_id)?,
        reviewer_id: step_agent(db, case_id, REVIEW)?,
        catalog: Kind::ALL
            .iter()
            .map(|&kind| {
                let template = kind.template();
                StepTemplate {
                    kind,
                    title: template.title,
                    sections: template.sections,
                    choices: template.choices,
                }
            })
            .collect(),
        default_fixes,
        editable: !is_busy(db, case_id)?,
    })
}

impl Studio {
    pub(crate) fn workflow(&self, case_id: Uuid) -> Result<WorkflowView> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        require_case(&txn, case_id)?;
        workflow_view(&txn, case_id, self.0.config.review_fixes)
    }

    /// Replaces the document steps of a case's workflow and the reviewer (CN-20). The
    /// conversation, the owner's confirmation and decision stay where they are. Documents
    /// already written stay; a step that now follows a newer document shows as out of date.
    pub(crate) fn edit_workflow(
        &self,
        case_id: Uuid,
        mut edit: EditWorkflow,
    ) -> Result<WorkflowView> {
        check_settings(&mut edit.steps)?;
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        require_quiet(&txn, case_id)?;
        for agent in edit
            .steps
            .iter()
            .map(|setting| setting.agent_id)
            .chain([edit.reviewer_id])
        {
            find_agent(&txn, case_id, agent, None)
                .map_err(|_| Error::invalid("Agent được chọn không thuộc đội của hồ sơ."))?;
        }
        number_steps(&txn, case_id, &mut edit.steps)?;
        let intake = step_agent(&txn, case_id, "conversation")?;
        write_steps(&txn, case_id, intake, &edit.steps, edit.reviewer_id)?;
        touch_case(&txn, case_id, &now())?;
        let view = workflow_view(&txn, case_id, self.0.config.review_fixes)?;
        txn.commit()?;
        Ok(view)
    }

    pub(crate) fn progress(&self, case_id: Uuid) -> Result<Progress> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        require_case(&txn, case_id)?;
        let steps = assess(&txn, case_id)?;
        let review = step_agent(&txn, case_id, REVIEW)?
            .map(|agent_id| -> Result<ReviewState> {
                let agent = find_agent(&txn, case_id, agent_id, None)?;
                Ok(ReviewState {
                    agent: agent.persona.name,
                    engine: agent.engine,
                    run: latest_run(&txn, case_id, Task::Review)?,
                })
            })
            .transpose()?;
        let accepted: bool = txn.query_row(
            "SELECT EXISTS(SELECT 1 FROM decisions x
                           JOIN documents d ON d.ordinal = x.document_ordinal
                           WHERE d.case_id = ?1 AND x.verdict = 'accepted')",
            [case_id],
            |row| row.get(0),
        )?;
        let decision_expired = accepted
            && !steps
                .iter()
                .all(|state| state.status == StepStatus::Accepted);
        Ok(Progress {
            confirmed_version: requirements::confirmed_version(&txn, case_id)?,
            decidable: all_current(&steps) && !is_busy(&txn, case_id)?,
            steps,
            review,
            decision_expired,
        })
    }

    /// Every version of a step's document, newest first, with what was said about it.
    pub(crate) fn documents(&self, case_id: Uuid, step: Step) -> Result<Vec<Document>> {
        let mut db = self.db()?;
        let txn = db.transaction()?;
        require_case(&txn, case_id)?;
        let mut stmt = txn.prepare(
            "SELECT d.ordinal, d.version, d.requirement_version, d.content, d.created_at,
                    r.agent_id, r.persona_version
             FROM documents d JOIN runs r ON r.id = d.run_id
             WHERE d.case_id = ?1 AND d.step = ?2 ORDER BY d.version DESC",
        )?;
        let rows = stmt
            .query_map(params![case_id, step.name()], |row| {
                Ok((
                    (
                        row.get::<_, i64>(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ),
                    (row.get::<_, Uuid>(5)?, row.get::<_, u32>(6)?),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(
                |(
                    (ordinal, version, requirement_version, content, created_at),
                    (agent, persona),
                )| {
                    // CN-37: who wrote this version, as that agent was then.
                    let writer = find_agent(&txn, case_id, agent, Some(persona))?;
                    Ok(Document {
                        version,
                        requirement_version,
                        content,
                        created_at,
                        author: writer.persona.name,
                        engine: writer.engine,
                        review: review::review(&txn, ordinal)?,
                        decision: review::decision(&txn, ordinal)?,
                    })
                },
            )
            .collect()
    }

    /// Runs the workflow from `from`, or from whatever is left to do. What follows starts by
    /// itself.
    pub(crate) async fn run_workflow(
        &self,
        case_id: Uuid,
        from: Option<Step>,
        key: String,
    ) -> Result<RunSummary> {
        self.start_task(case_id, key, move |db| {
            if let Some(step) = from {
                return Ok(Task::Write(step));
            }
            let states = assess(db, case_id)?;
            if let Some(state) = states.iter().find(|state| state.needs_writing()) {
                Ok(Task::Write(state.step))
            } else if states.iter().any(StepState::awaits_review) {
                Ok(Task::Review)
            } else {
                Err(Error::Conflict("Không còn bước nào cần chạy."))
            }
        })
        .await
    }

    /// Records what the owner wants changed in a step's document and has it rewritten.
    pub(crate) async fn revise(
        &self,
        case_id: Uuid,
        step: Step,
        mut note: String,
        key: String,
    ) -> Result<RunSummary> {
        clean_text(&mut note, MAX_NOTE, "Lý do sửa", true)?;
        self.start_task(case_id, key, move |db| {
            require_runnable(db, case_id, Task::Write(step))?;
            let document = assess(db, case_id)?
                .into_iter()
                .find(|state| state.step == step && state.current)
                .and_then(|state| state.document)
                .ok_or(Error::Conflict("Chỉ sửa được tài liệu mới nhất."))?;
            review::decide(db, document.ordinal, Verdict::Revise, Some(&note))?;
            Ok(Task::Write(step))
        })
        .await
    }

    /// Queues the task `choose` picks, once per key.
    async fn start_task(
        &self,
        case_id: Uuid,
        key: String,
        choose: impl FnOnce(&Connection) -> Result<Task> + Send + 'static,
    ) -> Result<RunSummary> {
        self.start_run(case_id, move |studio| {
            let mut db = studio.db()?;
            let txn = db.transaction_with_behavior(Immediate)?;
            require_case(&txn, case_id)?;
            let key = format!("workflow:{key}");
            let repeated: Option<Uuid> = txn
                .query_row(
                    "SELECT id FROM runs WHERE case_id = ?1 AND request_key = ?2",
                    params![case_id, key],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = repeated {
                return Ok((find_run(&txn, case_id, id)?, false));
            }
            let task = choose(&txn)?;
            let run = queue_task(&studio, &txn, case_id, task, &key)?;
            touch_case(&txn, case_id, &now())?;
            txn.commit()?;
            Ok((run, true))
        })
        .await
    }

    /// Accepts or drops the documents as they are now, whatever the reviewer said.
    pub(crate) fn decide(&self, case_id: Uuid, accept: bool) -> Result<()> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        require_quiet(&txn, case_id)?;
        let states = assess(&txn, case_id)?;
        if !all_current(&states) {
            return Err(Error::Conflict(
                "Chỉ quyết định được khi mọi tài liệu đã mới nhất.",
            ));
        }
        let (verdict, judgement) = if accept {
            (Verdict::Accepted, Judgement::Accepted)
        } else {
            (Verdict::Rejected, Judgement::Rejected)
        };
        for state in states {
            if let Some(document) = state.document
                && state.judgement != Some(judgement)
            {
                review::decide(&txn, document.ordinal, verdict, None)?;
            }
        }
        touch_case(&txn, case_id, &now())?;
        txn.commit()?;
        Ok(())
    }

    /// Stores what a successful workflow run wrote. Unusable output is returned as the reason
    /// the run failed, and nothing is stored.
    pub(crate) fn record_output(
        &self,
        db: &Connection,
        case_id: Uuid,
        run_id: Uuid,
        task: Task,
    ) -> Result<std::result::Result<(), String>> {
        match task {
            Task::Write(step) => self.record_document(db, case_id, run_id, step),
            Task::Review => review::record(db, self.workspace(case_id), run_id),
        }
    }

    /// The automatic checks come first: a document that fails them never reaches the reviewer.
    fn record_document(
        &self,
        db: &Connection,
        case_id: Uuid,
        run_id: Uuid,
        step: Step,
    ) -> Result<std::result::Result<(), String>> {
        let workspace = open_dir(&self.workspace(case_id))?;
        let output = PathBuf::from("outputs")
            .join(run_id.to_string())
            .join(step.file());
        let Ok(content) = read_text_at(&workspace, &output) else {
            return Ok(Err("Không đọc được tài liệu agent vừa viết.".into()));
        };
        let version: u32 = db.query_row(
            "SELECT requirement_version FROM runs WHERE id = ?1",
            [run_id],
            |row| row.get(0),
        )?;
        let requirement = requirements::find(db, case_id, version)?;
        let codes: Vec<_> = requirement.items.iter().map(|item| &*item.code).collect();
        // A step removed meanwhile is checked against its template alone.
        let sections = case_steps(db, case_id)?
            .into_iter()
            .find(|setting| setting.step == Some(step))
            .map(|setting| setting.sections)
            .unwrap_or_default();
        if let Err(reason) = check_document(step.template(), &sections, &content, &codes) {
            return Ok(Err(reason));
        }
        db.execute(
            "INSERT INTO documents
                 (case_id, step, version, requirement_version, run_id, content, created_at)
             SELECT ?1, ?2, 1 + coalesce(max(version), 0), ?3, ?4, ?5, ?6
             FROM documents WHERE case_id = ?1 AND step = ?2",
            params![case_id, step.name(), version, run_id, content, now()],
        )?;
        Ok(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(template: &Template, body: &str) -> String {
        template
            .sections
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let extra = if template.choices == Some(*name) {
                    body
                } else {
                    ""
                };
                format!("## {}. {name}\nNội dung YC-1.\n{extra}\n", index + 1)
            })
            .collect()
    }

    #[test]
    fn a_document_needs_every_section_and_every_code() {
        let full = document(&ANALYSIS, "");
        assert_eq!(check_document(&ANALYSIS, &[], &full, &["YC-1"]), Ok(()));
        let cut = full.replace("Ca sử dụng", "Khác");
        let reason = check_document(&ANALYSIS, &[], &cut, &["YC-1"]).unwrap_err();
        assert!(reason.contains("Ca sử dụng"), "{reason}");
        // YC-10 does not count as YC-1.
        let other = full.replace("YC-1", "YC-10");
        let reason = check_document(&ANALYSIS, &[], &other, &["YC-1", "YC-10"]).unwrap_err();
        assert!(
            reason.contains("YC-1.") && !reason.contains("YC-10"),
            "{reason}"
        );
    }

    #[test]
    fn every_kind_name_reads_back() {
        assert_eq!(Kind::ALL.len(), 9);
        for kind in Kind::ALL {
            let step = Step::first(kind);
            assert_eq!(Step::from_name(&step.name()), Some(step), "{}", step.name());
        }
    }

    #[test]
    fn an_analysis_diagram_must_be_a_plain_flowchart() {
        let with = |block: &str| {
            let body = document(&ANALYSIS, "").replace(
                "Quy trình mong muốn\nNội dung YC-1.\n",
                &format!("Quy trình mong muốn\nNội dung YC-1.\n{block}\n"),
            );
            check_document(&ANALYSIS, &[], &body, &["YC-1"])
        };
        assert_eq!(
            with("```mermaid\nflowchart TD\n  A[Nhận đơn] --> B\n```"),
            Ok(())
        );
        assert_eq!(with("~~~mermaid\ngraph LR\n  A --> B\n~~~"), Ok(()));
        // Other code blocks are not diagrams.
        assert_eq!(with("```\nclick here\n```"), Ok(()));
        for bad in [
            "```mermaid\nflowchart TD\n  A --> B",
            "```mermaid\n```",
            "```mermaid\nsequenceDiagram\n```",
            "```mermaid\n%%{init: {\"securityLevel\": \"loose\"}}%%\nflowchart TD\n```",
            "```mermaid\n---\nconfig:\n  theme: base\n---\nflowchart TD\n```",
            "```mermaid\nflowchart TD\n  click A \"https://example.com\"\n```",
            "```mermaid\nflowchart TD\n  A --> B; click A callback\n```",
        ] {
            assert!(with(bad).is_err(), "{bad}");
        }
        let huge = format!("```mermaid\nflowchart TD\n{}```", "  A --> B\n".repeat(600));
        assert!(with(&huge).is_err());
        let other = document(&ARCHITECTURE, "### A\n### B\n").replace(
            "Kiến trúc đề xuất\nNội dung YC-1.\n",
            "Kiến trúc đề xuất\nNội dung YC-1.\n```mermaid\nsequenceDiagram\n```\n",
        );
        assert!(check_document(&ARCHITECTURE, &[], &other, &["YC-1"]).is_err());
    }

    #[test]
    fn a_strategy_compares_two_or_three_choices() {
        for (count, accepted) in [(1, false), (2, true), (3, true), (4, false)] {
            let body = "### Phương án\n".repeat(count);
            let result = check_document(&STRATEGY, &[], &document(&STRATEGY, &body), &["YC-1"]);
            assert_eq!(result.is_ok(), accepted, "{count}: {result:?}");
        }
    }

    #[test]
    fn owner_sections_are_required_before_the_closing_two() {
        let extra = vec!["Ngân sách".to_owned()];
        let sections = ANALYSIS.sections_with(&extra);
        assert_eq!(
            &sections[sections.len() - 3..],
            ["Ngân sách", TRACE, QUESTIONS]
        );
        let full = document(&ANALYSIS, "");
        let reason = check_document(&ANALYSIS, &extra, &full, &["YC-1"]).unwrap_err();
        assert!(reason.contains("Ngân sách"), "{reason}");
        let with = format!("{full}## Ngân sách\nƯớc tính.\n");
        assert_eq!(check_document(&ANALYSIS, &extra, &with, &["YC-1"]), Ok(()));
    }

    #[test]
    fn extra_sections_are_checked() {
        let mut ok = vec![" Ngân sách ".to_owned(), "Rủi ro pháp lý".to_owned()];
        assert!(clean_sections(Kind::Analysis, &mut ok).is_ok());
        assert_eq!(ok[0], "Ngân sách");
        for bad in [
            vec!["".to_owned()],
            vec!["## Hai dòng\nx".to_owned()],
            vec!["Tác nhân".to_owned()],
            vec!["Câu hỏi".to_owned()],
            vec!["Ngân sách".to_owned(), "ngân sách".to_owned()],
            vec!["x".repeat(81)],
            vec!["Mục".to_owned(); 9],
        ] {
            assert!(
                clean_sections(Kind::Analysis, &mut bad.clone()).is_err(),
                "{bad:?}"
            );
        }
    }
}
