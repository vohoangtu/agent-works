# Đội Phần mềm: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Thêm đội `phan-mem` viết năm tài liệu (BA, PO, Architect, Tech Lead, PM), có điểm dừng cho phép yêu cầu sửa.

**Architecture:** Đội và mẫu tài liệu là hằng số Rust (`teams.rs`, `workflow.rs`). Điểm dừng đổi thành "chỉ dừng khi bước còn mới" và máy chủ trả thêm `held` để web hiện nút Yêu cầu sửa. Không có migration.

**Tech Stack:** Rust, Axum, SQLite; React, TypeScript, Vite.

**Spec:** `docs/superpowers/specs/2026-12-18-doi-phan-mem-design.md`

## Global Constraints

- Tên bước, tên vai, `Kind` mới: `backlog`, `architecture`, `design`, `plan` (một từ, không gạch nối). BA dùng `analysis`.
- Tệp: `backlog`, `kien-truc`, `thiet-ke-ky-thuat`, `ke-hoach-du-an` (đuôi `.md`).
- Mọi mẫu kết thúc bằng `TRACE, QUESTIONS`.
- UI và tài liệu viết tiếng Việt. Giữ nguyên CSP. Không sửa `tuzygent/`. Không thêm thư viện.
- Đội chỉ viết tài liệu và đọc mã chỉ đọc; không viết hay sửa mã.
- Làm trên nhánh `doi-phan-mem` tách từ `master`; không push.
- Kiểm tra máy chủ: `cargo fmt --manifest-path server/Cargo.toml -- --check`, `cargo clippy --manifest-path server/Cargo.toml --locked --all-targets -- -D warnings`, `cargo test --manifest-path server/Cargo.toml --locked`. Web: `(cd web && npm test && npm run build)`.

## Review Focus

- Yêu cầu sửa tại điểm dừng: viết lại xong vẫn đứng chờ, không chạy sang bước sau (Task 1).
- Reviewer bắt sửa bước có điểm dừng sau khi đã viết cả bộ: tự sửa và chạy tiếp, không dừng (Task 1).
- Yêu cầu đổi sau khi xong cả bộ: viết lại dây chuyền không dừng (Task 1).
- Điểm dừng ở bước cuối: dừng lần đầu, Reviewer bắt sửa thì không dừng (Task 1).
- Chủ dự án tắt điểm dừng của đội Phần mềm: một lần bấm chạy tới Reviewer (Task 3).

---

### Task 1: Điểm dừng chỉ dừng khi bước còn mới, và `held`

**Files:**
- Modify: `server/src/workflow.rs` (`StepState`, `assess`, `continue_after`)
- Modify: `server/tests/workflow.rs`

**Interfaces:**
- Produces: `StepState.held: bool` (serialize trong `GET /cases/{case}/progress`).
- `held` = bước có `setting.pause` **và** tài liệu đang current **và** không có lượt chạy nào của hồ sơ **và** chưa bước nào đứng sau có tài liệu **và** không phiên bản nào của bước này từng được Reviewer chấm.
- `continue_after`: sau `Task::Write(step)`, dừng khi bước thỏa `pause && không bước sau nào có tài liệu && chưa từng được chấm`; ngoài ra chạy tiếp như cũ. Viết một hàm dùng chung cho hai chỗ.

- [ ] **Step 1: Viết test hỏng** `a_pause_holds_only_a_fresh_step`, dùng hồ sơ Tư vấn, đặt `pause: true` cho `analysis` bằng `reshape`:

```rust
// lần chạy đầu dừng sau analysis
assert_eq!(settled(..).await, ["done", "waiting"]);
assert_eq!(progress["steps"][0]["held"], json!(true));
// revise tại chỗ dừng (POST /workflow/revise {"step":"analysis","note":"thêm ca sử dụng"})
assert_eq!(versions(.., "analysis").await, [2, 1]);
assert_eq!(versions(.., "strategy").await, Vec::<u64>::new());
assert_eq!(progress["steps"][0]["held"], json!(true));
// chạy tiếp: xong cả bộ
assert_eq!(progress["steps"][0]["held"], json!(false));
// xác nhận bản yêu cầu mới rồi chạy: analysis và strategy đều có thêm một phiên bản sau MỘT lần bấm
```

  Thêm test `a_reviewer_fix_of_a_paused_step_does_not_stop`: `pause` ở `strategy` (bước cuối), yêu cầu có `khó-tính`; lần đầu dừng (`held`), bấm chạy để Reviewer chấm; phiên bản `strategy` lên 3 mà không cần bấm thêm (`[3, 2, 1]`).
- [ ] **Step 2:** `cargo test --manifest-path server/Cargo.toml --locked --test workflow a_pause` → FAIL (`held` không có).
- [ ] **Step 3:** Cài đặt theo Interfaces. "Từng được chấm" là truy vấn `reviews JOIN documents` theo `case_id`, `step`.
- [ ] **Step 4:** Chạy cả `--test workflow` → PASS, kể cả `the_owner_reshapes_the_workflow`.
- [ ] **Step 5:** Commit `server/src/workflow.rs server/tests/workflow.rs`: "Điểm dừng chỉ giữ bước còn mới".

### Task 2: Nút Yêu cầu sửa tại điểm dừng

**Files:**
- Modify: `web/src/api.ts` (`StepState.held: boolean`), `web/src/documents/DocumentsScreen.tsx` (`DecideBar`, khoảng dòng 360 đến 470)

**Interfaces:**
- Consumes: `StepState.held` (Task 1), `onRevise(text)` sẵn có.

- [ ] **Step 1:** `DecideBar` hiện khi `progress.decidable` hoặc (`state.held` và đang xem bản mới nhất). Khi chỉ `held`: tiêu đề `Đang dừng chờ bạn: {title} v{version}`, câu `Reviewer chưa chấm. Bạn xem rồi yêu cầu sửa, hoặc chạy tiếp ở màn Tiến trình.`, chỉ có nút **Yêu cầu sửa** và liên kết "Mở Tiến trình"; không có Chấp nhận, Bỏ.
- [ ] **Step 2:** `(cd web && npm test && npm run build)` → PASS.
- [ ] **Step 3:** Commit: "Cho yêu cầu sửa tại điểm dừng". (Kiểm trên trình duyệt ở Task 5.)

### Task 3: Bốn mẫu tài liệu, đội `phan-mem`, điểm dừng mặc định

**Files:**
- Modify: `server/src/workflow.rs`, `server/src/review.rs`, `server/src/teams.rs`, `server/src/templates.rs`
- Modify: `server/tests/common/mod.rs` (CLI giả), `server/tests/workflow.rs`

**Interfaces:**
- `Kind::{Backlog, Architecture, Design, Plan}`; `Kind::ALL: [Self; 9]`.
- `Template` thêm `diagrams: bool` (true: `ANALYSIS`, `ARCHITECTURE`) và `code: bool` (true: `ARCHITECTURE`, `DESIGN`). `check_document` dùng `template.diagrams` thay so tên.
- `Team` thêm `pauses: &'static [Kind]` (rỗng cho ba đội cũ). `default_steps` đặt `pause` theo đó.
- `review.rs`: `criteria(step)` thêm `Criterion { id: "khop_ma", title: "Khớp mã", rule: "nhận định về mã có sẵn đúng với tệp được dẫn trong inputs/; không có mã thì không dẫn tệp." }` khi `step.template().code`; lời giao chấm ghi "(chỉ chấm cho …)" như `so_sanh`.

Mẫu (`title`, `sections` trước `TRACE, QUESTIONS`):

| const | title | sections | choices |
|---|---|---|---|
| `BACKLOG` | Backlog sản phẩm | Mục tiêu sản phẩm và người dùng; Phạm vi bản đầu; Backlog; User story và tiêu chí chấp nhận; Thứ tự phát hành | không |
| `ARCHITECTURE` | Kiến trúc giải pháp | Bối cảnh và ràng buộc; Hiện trạng hệ thống; Các phương án (`CHOICES`); Đề xuất và lý do; Kiến trúc đề xuất; Dữ liệu và tích hợp; Yêu cầu phi chức năng | `CHOICES` |
| `DESIGN` | Thiết kế kỹ thuật | Hiện trạng mã; Thành phần và trách nhiệm; Giao diện và mô hình dữ liệu; Chia việc; Chiến lược kiểm thử; Triển khai và quay lui | không |
| `PLAN` | Kế hoạch dự án | Phạm vi và mục tiêu; Mốc và lịch; Nguồn lực và vai trò; Phụ thuộc; Rủi ro và cách xử lý; Cách theo dõi | không |

`guidance`:
- `BACKLOG`: "Mục Backlog là bảng: mã US-n, việc người dùng cần, mức ưu tiên (Phải, Nên, Có thể), mã YC. Mỗi user story có tiêu chí chấp nhận kiểm được. Phạm vi bản đầu ghi rõ trong và ngoài."
- `ARCHITECTURE` và `DESIGN` cùng chèn đoạn này (một `const` hay `concat!`): "Nếu inputs/ có cây mã nguồn: đọc mã, bỏ qua target/, node_modules/, dist/, vendor/, .git/; dẫn đường dẫn tệp cho mỗi nhận định về mã; tách rõ phần giữ, đổi, thêm. Nếu không có mã nhưng nguồn mô tả hệ thống đang chạy: tả theo nguồn, dẫn nguồn, nói rõ chưa đọc mã. Nếu không có cả hai: mục hiện trạng ghi «Chưa có mã nguồn: hệ thống làm mới.», không bịa tên tệp. Không chép khóa, mật khẩu hay nội dung .env vào tài liệu."
- `ARCHITECTURE` thêm: "Mục Các phương án có 2 đến 3 phương án, mỗi phương án một tiêu đề `### `, không dùng thêm tiêu đề `### `. Mục Kiến trúc đề xuất thêm một sơ đồ trong khối ```mermaid bắt đầu bằng `flowchart TD`, tối đa 15 ô, nhãn trong ngoặc kép, không dùng click hay %%{ }%%."
- `DESIGN` thêm: "Mục Chia việc là bảng: việc, mã US, phụ thuộc, cỡ (S, M, L)."
- `PLAN`: "Mốc dựa trên bảng Chia việc và Thứ tự phát hành. Ngày và công sức là ước tính thì ghi «ước tính, chưa kiểm chứng»."

Đội: `id: "phan-mem"`, `name: "Phần mềm"`, `description: "Phân tích, backlog, kiến trúc, thiết kế kỹ thuật và kế hoạch dự án; đọc mã nếu có, không viết mã."`, roles `INTAKE_ROLE`, `analysis` (vai BA như đội Tư vấn), `backlog` (Product Owner), `architecture` (Solution Architect), `design` (Tech Lead), `plan` (Project Manager), `REVIEWER_ROLE`; `steps` theo thứ tự đó; `pauses: &[Kind::Backlog, Kind::Architecture]`. `objective`, `instructions` mỗi vai một câu theo mẫu tương ứng.

- [ ] **Step 1: Test hỏng.**
  - Unit `every_kind_name_reads_back`: với mọi `Kind::ALL`, `Step::from_name(&Step::first(kind).name()) == Some(Step::first(kind))`, và `ALL.len() == 9`.
  - Sửa `other_teams_bring_their_own_roles_and_steps`: `ids == ["tu-van","marketing","social","phan-mem"]`.
  - Mới `the_software_team_stops_twice_then_finishes`: tạo hồ sơ `team: "phan-mem"`, workflow có `pause` = `[false,true,true,false,false]`; lần chạy 1 có tài liệu `analysis`, `backlog`; lần 2 thêm `architecture`; lần 3 đủ năm và Reviewer chấm đạt. Báo cáo của `architecture` có tiêu chí "Khớp mã" và "So sánh được mất", của `design` có "Khớp mã".
  - Mới `the_software_team_runs_through_without_pauses`: `reshape` tắt hết `pause`, một lần chạy đạt cả năm.
- [ ] **Step 2:** `cargo test ... --locked` → FAIL.
- [ ] **Step 3:** Cài đặt. CLI giả trong `common/mod.rs`: thêm bốn nhánh tên tệp (`backlog.md|backlog-[0-9]*.md`, …) với đúng mục trong bảng; ở nhánh chấm thêm `khop_ma` cho `architecture|design` và `so_sanh` cho `architecture`. Mở rộng `an_analysis_diagram_must_be_a_plain_flowchart` thêm một khẳng định: `ARCHITECTURE` cũng từ chối `sequenceDiagram`.
- [ ] **Step 4:** fmt, clippy, test → PASS. Chạy thêm bài `--ignored`: `STUDIO_TEST_AGENT_CTL="$HOME/.cargo/bin/agent-ctl" cargo test --manifest-path server/Cargo.toml --locked --test milestone_one -- --ignored` → PASS.
- [ ] **Step 5:** Commit: "Thêm đội Phần mềm".

### Task 4: Nhãn trên web và tài liệu

**Files:**
- Modify: `web/src/api.ts` (`Kind`, `TEAM_NAMES`), `web/src/progress/status.ts` (tên tệp theo `Kind`), `web/src/templates/summary.ts` (tiêu đề), `web/src/team/TeamScreen.tsx` (ảnh đại diện)
- Modify: `web/src/progress/status.test.ts`, `server/README.md`, `FUNCTIONS.md`, `PLAN.md`

**Interfaces:**
- Consumes: tên `Kind`, tên tệp, tiêu đề ở Task 3.

- [ ] **Step 1: Test hỏng** trong `status.test.ts`: `fileOf('architecture') === 'kien-truc'`, `fileOf('design-2') === 'thiet-ke-ky-thuat-2'`, `fileOf('plan') === 'ke-hoach-du-an'`, `fileOf('backlog') === 'backlog'`.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3:** Thêm giá trị; `TEAM_NAMES['phan-mem'] = 'Phần mềm'`. Kiểm `WorkflowScreen`, `draft.ts`: nếu có chỗ "về quy trình mặc định" đặt `pause: false`, lấy điểm dừng theo đội.
- [ ] **Step 4:** `npm test && npm run build` → PASS.
- [ ] **Step 5:** Tài liệu: `server/README.md` (đội, `kind` mới, `held`, hành vi điểm dừng, tiêu chí Khớp mã); `FUNCTIONS.md` thêm CN-58 "Đội Phần mềm" (M9 thành CN-52 → CN-58); `PLAN.md` mục 4, ghi khác với đội "Software (Developer, Reviewer code)" vẫn để sau.
- [ ] **Step 6:** Commit: "Nhãn và tài liệu cho đội Phần mềm".

### Task 5: Nghiệm thu với engine thật và trình duyệt

**Files:** Modify: `PLAN.md` (ghi kết quả). Script thử để trong thư mục scratchpad, không commit.

- [ ] **Step 1:** Studio thử riêng (`STUDIO_DATA_DIR` tạm, `STUDIO_PORT` khác 8710, `STUDIO_ATTACHMENT_ROOT` là thư mục tạm). Chép `server/` (bỏ `target/`) vào đó và gắn vào một hồ sơ `phan-mem`; mọi agent dùng `claude`/`haiku`.
- [ ] **Step 2:** Chạy trọn: hai điểm dừng, một lần Yêu cầu sửa tại Backlog. Ghi thời gian từng bước. **Bước nào quá giờ thì dừng lại báo chủ dự án, chưa chỉnh.**
- [ ] **Step 3:** Soát năm đường dẫn tệp được dẫn trong `kien-truc.md`, `thiet-ke-ky-thuat.md`: tệp phải tồn tại. Tìm chuỗi giống khóa trong cả năm tài liệu.
- [ ] **Step 4:** Hai hồ sơ không gắn mã: hệ thống mới (mục hiện trạng ghi «Chưa có mã nguồn: hệ thống làm mới.») và hệ thống cũ chỉ tả bằng lời (không được ghi câu đó).
- [ ] **Step 5:** Chrome, 1440px và 375px, sáng và tối: thanh Yêu cầu sửa tại điểm dừng, sơ đồ trong Kiến trúc, chọn đội khi tạo hồ sơ, màn Mẫu.
- [ ] **Step 6:** Ghi kết quả vào `PLAN.md`, xóa dữ liệu thử, commit: "Ghi kết quả nghiệm thu đội Phần mềm".
