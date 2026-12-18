//! The teams a case can start with (CN-57). A team names its roles, the document steps of its
//! default workflow and the role that reviews them. Every team keeps the intake and reviewer
//! roles, because the conversation and the review loop are the same for all of them.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    error::{Error, Result},
    model::Persona,
    workflow::Kind,
};

/// The team of cases created before there were teams, and of a new case that names none.
pub(crate) const DEFAULT_TEAM: &str = "tu-van";
pub(crate) const INTAKE: &str = "intake";
pub(crate) const REVIEWER: &str = "reviewer";

/// One agent of a team: its slot and Studio's built-in persona for it.
pub(crate) struct Role {
    pub slot: &'static str,
    name: &'static str,
    objective: &'static str,
    instructions: &'static str,
}

pub(crate) struct Team {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub roles: &'static [Role],
    /// The document steps of the default workflow, in order. The first step of each kind is
    /// written by the role whose slot is the kind's step name.
    pub steps: &'static [Kind],
    /// The steps the default workflow waits at, so the owner reads them before others build on
    /// them.
    pub pauses: &'static [Kind],
}

/// A team as the web shows it.
#[derive(Debug, Serialize)]
pub(crate) struct TeamView {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub slots: Vec<&'static str>,
    pub steps: &'static [Kind],
}

const INTAKE_ROLE: Role = Role {
    slot: INTAKE,
    name: "Người tiếp nhận",
    objective: "Làm rõ nhu cầu và tóm tắt thành các yêu cầu có mã YC-n.",
    instructions: "Giữ nguyên mã đã có. Ghi điểm có thể chốt sau vào Câu hỏi mở. Chỉ hỏi khi cần \
                   câu trả lời để tiếp tục.",
};

const REVIEWER_ROLE: Role = Role {
    slot: REVIEWER,
    name: "Reviewer",
    objective: "Kiểm tra tài liệu đủ yêu cầu, nhất quán và bám nguồn.",
    instructions: "Chấm từng tiêu chí, chỉ ra mã YC-n còn thiếu, chỗ cần sửa và lý do kết luận.",
};

pub(crate) const TEAMS: &[Team] = &[
    Team {
        id: DEFAULT_TEAM,
        name: "Tư vấn",
        description: "Phân tích nghiệp vụ rồi so sánh phương án chiến lược.",
        roles: &[
            INTAKE_ROLE,
            Role {
                slot: "analysis",
                name: "Chuyên viên phân tích nghiệp vụ",
                objective: "Phân tích tác nhân, quy trình, quy tắc nghiệp vụ, dữ liệu và ca sử dụng.",
                instructions: "So sánh quy trình hiện tại với quy trình mong muốn. Dẫn mã YC-n \
                               hoặc tài liệu nguồn cho nhận định.",
            },
            Role {
                slot: "strategy",
                name: "Chuyên viên chiến lược",
                objective: "So sánh 2–3 phương án và đề xuất một phương án có lý do.",
                instructions: "Nêu lợi ích, hạn chế, rủi ro, nguồn lực và bước tiếp theo của \
                               từng phương án.",
            },
            REVIEWER_ROLE,
        ],
        steps: &[Kind::Analysis, Kind::Strategy],
        pauses: &[],
    },
    Team {
        id: "marketing",
        name: "Marketing",
        description: "Nghiên cứu thị trường rồi so sánh hướng chiến dịch, có lịch, ngân sách và \
                      cách đo.",
        roles: &[
            INTAKE_ROLE,
            Role {
                slot: "market",
                name: "Chuyên viên nghiên cứu thị trường",
                objective: "Phân tích khách hàng mục tiêu, đối thủ, kênh tiếp cận và thông điệp.",
                instructions: "Dẫn mã YC-n hoặc tài liệu nguồn cho nhận định. Số liệu thị trường \
                               phải có nguồn, hoặc ghi rõ là ước tính.",
            },
            Role {
                slot: "campaign",
                name: "Chuyên viên kế hoạch chiến dịch",
                objective: "So sánh 2–3 hướng chiến dịch và đề xuất một hướng có lý do.",
                instructions: "Nêu mục tiêu đo được, kênh, lịch triển khai, ngân sách và cách đo \
                               của từng hướng.",
            },
            REVIEWER_ROLE,
        ],
        steps: &[Kind::Market, Kind::Campaign],
        pauses: &[],
    },
    Team {
        id: "social",
        name: "Social",
        description: "Hiểu khán giả rồi lập kế hoạch kênh, nội dung, lịch đăng và cách trả lời \
                      bình luận, tin nhắn.",
        roles: &[
            INTAKE_ROLE,
            Role {
                slot: "market",
                name: "Chuyên viên nghiên cứu khán giả",
                objective: "Phân tích khán giả mục tiêu, đối thủ trên mạng xã hội và thông điệp.",
                instructions: "Dẫn mã YC-n hoặc tài liệu nguồn cho nhận định. Số liệu về kênh \
                               phải có nguồn, hoặc ghi rõ là ước tính.",
            },
            Role {
                slot: "channel",
                name: "Chuyên viên nội dung mạng xã hội",
                objective: "Lập kế hoạch kênh, trụ cột nội dung, lịch đăng và cách trả lời bình \
                            luận, tin nhắn.",
                instructions: "Chọn kênh theo khán giả mục tiêu. Ghi rõ việc nào agent tự làm, \
                               việc nào phải báo chủ dự án.",
            },
            REVIEWER_ROLE,
        ],
        steps: &[Kind::Market, Kind::Channel],
        pauses: &[],
    },
    Team {
        id: "phan-mem",
        name: "Phần mềm",
        description: "Phân tích, backlog, kiến trúc, thiết kế kỹ thuật và kế hoạch dự án; đọc mã \
                      nếu có, không viết mã.",
        roles: &[
            INTAKE_ROLE,
            Role {
                slot: "analysis",
                name: "Chuyên viên phân tích nghiệp vụ",
                objective: "Phân tích tác nhân, quy trình, quy tắc nghiệp vụ, dữ liệu và ca sử dụng.",
                instructions: "So sánh quy trình hiện tại với quy trình mong muốn. Dẫn mã YC-n hoặc tài liệu nguồn cho nhận định.",
            },
            Role {
                slot: "backlog",
                name: "Product Owner",
                objective: "Biến yêu cầu thành backlog có thứ tự ưu tiên và tiêu chí chấp nhận.",
                instructions: "Mỗi việc gắn với mã YC-n. Tách rõ phần làm ở bản đầu và phần để sau.",
            },
            Role {
                slot: "architecture",
                name: "Solution Architect",
                objective: "So sánh các phương án kiến trúc và đề xuất một phương án có lý do.",
                instructions: "Đọc mã nếu có. Nêu được mất, rủi ro và yêu cầu phi chức năng.",
            },
            Role {
                slot: "design",
                name: "Tech Lead",
                objective: "Thiết kế thành phần, giao diện, dữ liệu và chia việc cho lập trình viên.",
                instructions: "Bám kiến trúc đã đề xuất và backlog. Không viết mã, chỉ mô tả thiết kế.",
            },
            Role {
                slot: "plan",
                name: "Project Manager",
                objective: "Lập kế hoạch mốc, nguồn lực, phụ thuộc và rủi ro.",
                instructions: "Dựa trên bảng chia việc. Không hứa ngày khi chưa có cơ sở.",
            },
            REVIEWER_ROLE,
        ],
        steps: &[
            Kind::Analysis,
            Kind::Backlog,
            Kind::Architecture,
            Kind::Design,
            Kind::Plan,
        ],
        pauses: &[Kind::Backlog, Kind::Architecture],
    },
];

pub(crate) fn find_team(id: &str) -> Result<&'static Team> {
    TEAMS
        .iter()
        .find(|team| team.id == id)
        .ok_or(Error::NotFound)
}

/// The team a new case asks for; an unknown name is the owner's mistake, not a missing page.
pub(crate) fn chosen_team(id: Option<&str>) -> Result<&'static Team> {
    find_team(id.unwrap_or(DEFAULT_TEAM))
        .map_err(|_| Error::invalid("Studio không có đội này. Hãy chọn đội khác."))
}

/// The team a case was created with.
pub(crate) fn case_team(db: &Connection, case_id: Uuid) -> Result<&'static Team> {
    let id: String = db
        .query_row("SELECT team FROM cases WHERE id = ?1", [case_id], |row| {
            row.get(0)
        })
        .optional()?
        .ok_or(Error::NotFound)?;
    find_team(&id)
}

impl Team {
    /// Studio's built-in persona of each role, in slot order.
    pub(crate) fn personas(&self) -> impl Iterator<Item = (&'static str, Persona)> + use<> {
        self.roles.iter().map(|role| {
            (
                role.slot,
                Persona {
                    name: role.name.into(),
                    role: role.name.into(),
                    tone: "Rõ ràng, ngắn gọn, tiếng Việt.".into(),
                    objective: role.objective.into(),
                    instructions: role.instructions.into(),
                },
            )
        })
    }

    pub(crate) fn require_slot(&self, slot: &str) -> Result<()> {
        if self.roles.iter().any(|role| role.slot == slot) {
            Ok(())
        } else {
            Err(Error::NotFound)
        }
    }

    pub(crate) fn view(&self) -> TeamView {
        TeamView {
            id: self.id,
            name: self.name,
            description: self.description,
            slots: self.roles.iter().map(|role| role.slot).collect(),
            steps: self.steps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workflow::Step;

    #[test]
    fn every_default_step_has_its_writer() {
        for team in TEAMS {
            team.require_slot(INTAKE).unwrap();
            team.require_slot(REVIEWER).unwrap();
            for &kind in team.steps {
                team.require_slot(&Step::first(kind).name()).unwrap();
            }
        }
    }
}
