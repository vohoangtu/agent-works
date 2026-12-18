use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    error::{Error, Result},
    workflow::{CaseStatus, StepStatus, Waiting},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewCase {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// A saved workflow to start from (CN-21); Studio's own workflow when absent.
    #[serde(default)]
    pub workflow_template: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct Case {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
    /// Set while the case is archived: hidden from the main list, still usable.
    pub archived_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CaseSummary {
    #[serde(flatten)]
    pub case: Case,
    pub status: CaseStatus,
    /// What the case waits for the owner to do (CN-55).
    pub waiting: Vec<Waiting>,
    /// Where each document step stands, in workflow order, for the progress dots in the list.
    pub steps: Vec<StepStatus>,
    /// The workflow has the reviewer's step, so the list shows a dot for it too.
    pub reviewed: bool,
}

/// A change to a case's name, description or archive state; absent fields stay as they are.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditCase {
    pub name: Option<String>,
    pub description: Option<String>,
    pub archived: Option<bool>,
}

/// Deleting a case for good needs its exact name, typed again.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteCase {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Persona {
    pub name: String,
    pub role: String,
    pub tone: String,
    pub objective: String,
    pub instructions: String,
}

impl Persona {
    pub(crate) fn validate(&mut self) -> Result<()> {
        clean_text(&mut self.name, 120, "Tên agent", true)?;
        clean_text(&mut self.role, 160, "Vai trò", true)?;
        clean_text(&mut self.tone, 300, "Giọng điệu", true)?;
        clean_text(&mut self.objective, 2000, "Mục tiêu", true)?;
        clean_text(&mut self.instructions, 8000, "Chỉ dẫn", true)
    }

    /// The profile `agent-ctl` loads. Approved lessons (CN-51) follow the core values, so the
    /// engine reads them with the persona of this agent and no other.
    pub(crate) fn cli_profile(&self, agent: &Agent, lessons: &[String]) -> Value {
        let values: Vec<String> = ["Bám sát nguồn", "Nêu rõ câu hỏi mở"]
            .into_iter()
            .map(String::from)
            .chain(
                lessons
                    .iter()
                    .map(|lesson| format!("Bài học đã được chủ dự án duyệt: {lesson}")),
            )
            .collect();
        json!({
            "identity": {
                "id": agent.id,
                "name": self.name,
                "description": self.role,
                "autonomy_level": "Full",
                "created_at": agent.created_at
            },
            "role": {
                "role_code": agent.slot,
                "title": self.role,
                "primary_domain": "Tư vấn kinh doanh",
                "capabilities": []
            },
            "soul": {
                "persona": self.instructions,
                "tone_of_voice": self.tone,
                "core_values": values
            },
            "mission": {
                "high_level_objective": self.objective,
                "kpis": [],
                "constraints": [
                    "Chỉ tạo tài liệu được giao trong thư mục đầu ra.",
                    "Tài liệu đầu vào chỉ dùng làm nguồn.",
                    "Không gửi, đăng, xóa hay thanh toán.",
                    "Ghi rõ số liệu chưa kiểm chứng."
                ]
            }
        })
    }
}

#[derive(Debug, Serialize)]
pub struct Agent {
    pub id: Uuid,
    pub slot: String,
    pub version: u32,
    pub engine: String,
    /// The model passed to the engine; `None` uses the engine's configured default.
    pub model: Option<String>,
    pub created_at: String,
    pub persona: Persona,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditPersona {
    pub version: u32,
    pub engine: String,
    #[serde(default)]
    pub model: Option<String>,
    pub persona: Persona,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestorePersona {
    pub version: u32,
    pub restore_version: u32,
}

#[derive(Debug, Serialize)]
pub struct Input {
    pub id: Uuid,
    pub name: String,
    pub source: Option<String>,
    pub size: Option<u64>,
    pub created_at: String,
}

impl Input {
    pub(crate) fn relative_path(&self) -> std::path::PathBuf {
        let dir = std::path::PathBuf::from("inputs").join(self.id.to_string());
        match self.source {
            Some(_) => dir,
            None => dir.join(&self.name),
        }
    }
}

pub(crate) fn clean_text(
    value: &mut String,
    max_chars: usize,
    label: &str,
    required: bool,
) -> Result<()> {
    let trimmed = value.trim();
    if (required && trimmed.is_empty())
        || trimmed.chars().count() > max_chars
        || trimmed.contains('\0')
    {
        return Err(Error::invalid(format!(
            "{label} không hợp lệ hoặc vượt {max_chars} ký tự."
        )));
    }
    *value = trimmed.to_owned();
    Ok(())
}

/// A model name goes to `agent-ctl run --model` as one argument. Blank means the engine's
/// default; anything but plain name characters is refused so it can never read as a flag.
pub(crate) fn clean_model(model: Option<String>) -> Result<Option<String>> {
    let Some(model) = model.map(|model| model.trim().to_owned()) else {
        return Ok(None);
    };
    if model.is_empty() {
        return Ok(None);
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-:/@[]".contains(c);
    if model.len() > 128 || model.starts_with('-') || !model.chars().all(plain) {
        return Err(Error::invalid(
            "Tên model chỉ gồm chữ, số và . _ - : / @ [ ], tối đa 128 ký tự.",
        ));
    }
    Ok(Some(model))
}

pub(crate) fn default_team() -> impl Iterator<Item = (&'static str, Persona)> {
    [
        (
            "intake",
            "Người tiếp nhận",
            "Làm rõ nhu cầu và tóm tắt thành các yêu cầu có mã YC-n.",
            "Giữ nguyên mã đã có. Ghi điểm có thể chốt sau vào Câu hỏi mở. Chỉ hỏi khi cần câu trả lời để tiếp tục.",
        ),
        (
            "analysis",
            "Chuyên viên phân tích nghiệp vụ",
            "Phân tích tác nhân, quy trình, quy tắc nghiệp vụ, dữ liệu và ca sử dụng.",
            "So sánh quy trình hiện tại với quy trình mong muốn. Dẫn mã YC-n hoặc tài liệu nguồn cho nhận định.",
        ),
        (
            "strategy",
            "Chuyên viên chiến lược",
            "So sánh 2–3 phương án và đề xuất một phương án có lý do.",
            "Nêu lợi ích, hạn chế, rủi ro, nguồn lực và bước tiếp theo của từng phương án.",
        ),
        (
            "reviewer",
            "Reviewer",
            "Kiểm tra tài liệu đủ yêu cầu, nhất quán và bám nguồn.",
            "Chấm từng tiêu chí, chỉ ra mã YC-n còn thiếu, chỗ cần sửa và lý do kết luận.",
        ),
    ]
    .into_iter()
    .map(|(slot, name, objective, instructions)| {
        (slot, Persona {
            name: name.into(),
            role: name.into(),
            tone: "Rõ ràng, ngắn gọn, tiếng Việt.".into(),
            objective: objective.into(),
            instructions: instructions.into(),
        })
    })
}
