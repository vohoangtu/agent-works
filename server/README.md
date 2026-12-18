# Backend AgentWorkspace

Backend cung cấp API cho hồ sơ, đội Tư vấn, persona, tài liệu đầu vào, vòng đời lượt chạy, hội thoại với Người tiếp nhận, bản yêu cầu quy trình viết tài liệu và nghiệm thu. Nó cũng phục vụ giao diện web trong `web/`.

## Chạy trên Linux

Cần Rust, Linux có hỗ trợ `pidfd`, Bubblewrap hỗ trợ `--ro-bind-fd` và `--info-fd`, cùng `agent-ctl` đã kiểm chứng ở Mốc 0. Giao diện web cần thêm Node 26 và npm.

```bash
(cd web && npm ci && npm run build)
cargo run --manifest-path server/Cargo.toml --locked
```

Mở `http://127.0.0.1:8710` rồi đăng nhập bằng mật khẩu (CN-52). Studio nghe tại `127.0.0.1:8710` và chỉ có một người dùng. Khi khởi động lần đầu, Studio tạo mã truy cập riêng ở `~/.local/share/agent-workspace/access-token`. Khi chưa có mật khẩu, mã này là **mã cài đặt**: nhập nó cùng mật khẩu mới (8 đến 128 ký tự) ở màn đăng nhập, hoặc vào **Cài đặt hệ thống → Đặt mật khẩu**. Từ lúc có mật khẩu, mã truy cập không còn mở được Studio.

Mỗi lần đăng nhập nhận một khóa phiên ngẫu nhiên, giữ 30 ngày; Studio chỉ lưu mã băm SHA-256 của nó. Gửi khóa qua tiêu đề `Authorization: Bearer <khóa>`. Sai mật khẩu 5 lần liền thì Studio ngừng kiểm tra trong 60 giây (`429`). Đổi mật khẩu đăng xuất mọi trình duyệt khác. Yêu cầu từ trình duyệt phải cùng địa chỉ với server (chặn theo `Origin` và `Host`).

| Biến môi trường | Mặc định |
|---|---|
| `STUDIO_DATA_DIR` | `~/.local/share/agent-workspace` |
| `STUDIO_ATTACHMENT_ROOT` | Thư mục nhà của người dùng |
| `STUDIO_AGENT_CTL` | `~/.cargo/bin/agent-ctl` (đổi được trên màn Hệ thống) |
| `STUDIO_ENGINES_CONFIG` | `spike/moc-0/cau-hinh/studio.toml` |
| `STUDIO_ANTIGRAVITY_STATUS` | `spike/moc-0/dang-nhap-agy-sandbox.sh` |
| `STUDIO_TIMEOUT_SECONDS` | `300` (đổi được trên màn Hệ thống) |
| `STUDIO_REVIEW_FIXES` | `2` |
| `STUDIO_PORT` | `8710` |
| `STUDIO_WEB_DIR` | `web/dist` |

Đường dẫn `agent-ctl` và thời gian chờ lưu trên màn Hệ thống được ghi vào SQLite và thắng biến môi trường ở các lần khởi động sau; đường dẫn đã lưu mà không còn chạy được thì Studio dùng giá trị lúc khởi động.

Tệp web được phục vụ không cần mã, kèm CSP chỉ cho tải từ chính Studio. Mọi đường dẫn `/api` cần khóa phiên, trừ ba đường dẫn đăng nhập ở bảng dưới. Khi sửa giao diện, chạy `npm run dev` trong `web/` để build lại liên tục rồi tải lại trang.

## API

Các đường dẫn trong bảng bắt đầu bằng `/api`. Đường dẫn có `{case}`, `{agent}` hoặc `{input}` nhận mã UUID trả về khi tạo.

| Phương thức | Đường dẫn | Nội dung |
|---|---|---|
| `POST` | `/cases` | JSON gồm `name`, `description` tùy chọn, `team` tùy chọn (`tu-van` mặc định, `marketing`, `social`, `phan-mem`; CN-57, CN-58) và `workflow_template` tùy chọn (ID mẫu quy trình). Hồ sơ chép các vai trò từ mẫu của đội đó và quy trình từ mẫu đã chọn, hoặc quy trình mặc định của đội. Đội không có, mẫu không còn hoặc mẫu của đội khác thì trả `400`. Mẫu quy trình không kèm `team` thì hồ sơ theo đội của mẫu |
| `GET` | `/cases`, `/cases/{case}` | Danh sách hoặc chi tiết hồ sơ, kèm `team`, `status` (`talking`, `needs_you`, `working`, `reviewing`, `stale`, `done`, `rejected`), `archived_at` và `waiting`: việc đang chờ bạn, gấp nhất trước, mỗi việc có `kind` (`confirm`, `retry`, `run`, `resume`, `fix`, `review`, `decide`, `lessons`: bài học agent đề xuất chờ duyệt), `step` và `text`; `steps` là trạng thái từng bước viết tài liệu và `reviewed` cho biết quy trình có bước Reviewer. Danh sách hỗ trợ `?q=` theo tên; mặc định ẩn hồ sơ đã lưu trữ, `?archived=true` chỉ lấy hồ sơ đã lưu trữ |
| `PATCH` | `/cases/{case}` | JSON tùy chọn `name`, `description`, `archived` (`true` lưu trữ, `false` đưa về danh sách chính) |
| `DELETE` | `/cases/{case}` | JSON `{"name": ...}` gõ lại đúng tên hồ sơ. Xóa hẳn dữ liệu, workspace, thư mục lượt chạy và persona; thư mục gắn từ máy giữ nguyên. Trả `204`; `400` khi tên không khớp, `409` khi còn lượt đang chạy |
| `GET` | `/cases/{case}/workflow` | Quy trình của hồ sơ: `intake_id`, các bước viết (`steps` gồm `step`, `kind`, `agent_id`, `title`, `inputs`, `pause`, `sections`, `max_fixes`), `reviewer_id`, danh mục mẫu (`catalog`), số lần tự sửa mặc định (`default_fixes`) và `editable` |
| `PUT` | `/cases/{case}/workflow` | JSON gồm `steps` (0 đến 12 bước, theo thứ tự chạy) và `reviewer_id` (CN-20). Mỗi bước có `kind` (mẫu tài liệu: `analysis`, `strategy` của đội Tư vấn; `market`, `campaign` của Marketing; `market`, `channel` của Social; `analysis`, `backlog`, `architecture`, `design`, `plan` của Phần mềm) và `step`: tên bước đã có, hoặc `null` cho bước mới; Studio đặt tên `analysis`, `analysis-2`, … Đổi `kind` của bước cũ tạo bước mới. `title` tùy chọn (tối đa 80 ký tự, một dòng); `inputs` là vị trí các bước đứng trước mà bước này đọc, `null` là đọc hết; `pause` dừng sau bước đó; `sections` thêm tối đa 8 mục bắt buộc trước hai mục cuối; `max_fixes` 0 đến 5 lần tự sửa sau khi Reviewer chấm chưa đạt (CN-26), `null` theo mặc định. Agent phải thuộc đội của hồ sơ. Quy trình không có bước nào chỉ gồm trao đổi và xác nhận. Trả `409` khi quy trình đang chạy |
| `POST` | `/cases/{case}/workflow/template` | JSON gồm `name` (tối đa 80 ký tự). Lưu quy trình đã lưu của hồ sơ thành mẫu (CN-21); agent được ghi theo vai trò (`slot`), không theo ID. Tên trùng (không phân biệt hoa thường) trả `409` |
| `GET` | `/workflow-templates` | Các mẫu quy trình: `id`, `team`, `name`, `steps` (`kind`, `slot`, `title`, `inputs`, `pause`, `sections`, `max_fixes`), `reviewer`, `created_at` |
| `DELETE` | `/workflow-templates/{template}` | Xóa mẫu. Hồ sơ đã tạo từ mẫu giữ bản chép của nó |
| `GET` | `/team-template` | Các đội và mẫu cho hồ sơ mới (CN-50, CN-57): mỗi đội có `id`, `name`, `description`, `slots` (Intake, các vai viết, Reviewer), `steps` (quy trình mặc định) và `agents`; mỗi vai trò có `slot`, `engine`, `model`, `persona`, `updated_at` (`null` khi là bản gốc của Studio) |
| `PUT` | `/team-template/{team}/{slot}` | JSON gồm `engine`, `model` (tùy chọn) và `persona`. Chỉ hồ sơ tạo sau đó của đội đó nhận bản mới. Đội hoặc vai trò không có thì trả `404` |
| `DELETE` | `/team-template/{team}/{slot}` | Đưa vai trò của đội về persona gốc của Studio |
| `GET` | `/team-template/lessons` | Bài học có sẵn của mẫu đội (CN-51): `id`, `team`, `slot`, `text`, `created_at`. Hồ sơ tạo sau đó của đúng đội nhận các bài này ở trạng thái đã duyệt, đánh dấu `from_template` |
| `DELETE` | `/team-template/lessons/{lesson}` | Gỡ bài học khỏi mẫu đội. Hồ sơ đã tạo giữ bản chép của nó. Trả `204` |
| `GET` | `/cases/{case}/lessons` | Bài học của hồ sơ (CN-51): `lessons` (`id`, `agent_id`, `text`, `reason`, `status` là `proposed`, `approved`, `rejected` hoặc `revoked`, `from_template`, `in_template`, `created_at`, `decided_at`) và `agents`: agent nào có tài liệu đã chấp nhận để rút bài học (`documents`) cùng lượt rút gần nhất (`run`) |
| `POST` | `/cases/{case}/lessons/propose` | JSON `{"agent_id": ...}`. Cần `Idempotency-Key`. Agent đọc các tài liệu nó viết mà bạn đã chấp nhận, cùng các bài đã từ chối hoặc thu hồi để không đề xuất lại, rồi đề xuất tối đa 3 bài học (mỗi bài đến 300 ký tự). Trả `202` cùng lượt chạy (`lessons: true`); `409` khi agent chưa có tài liệu đã chấp nhận hoặc đang rút bài học |
| `PUT` | `/cases/{case}/lessons/{lesson}` | JSON gồm `action` (`approve`, `reject`, `revoke`, `template`) và `text` tùy chọn khi duyệt (lời bạn sửa). Mỗi agent có tối đa 20 bài đã duyệt; chỉ bài đã duyệt được nạp vào persona của đúng agent đó ở các lượt sau. `template` chép bài đã duyệt vào mẫu của đội hồ sơ, bỏ qua nếu mẫu đã có đúng bài đó |
| `DELETE` | `/cases/{case}/lessons/{lesson}` | Xóa hẳn một bài học. Trả `204` |
| `GET` | `/cases/{case}/agents`, `/cases/{case}/agents/{agent}` | Đội của hồ sơ (Intake, các vai viết theo thứ tự tạo, Reviewer) hoặc persona hiện tại |
| `PUT` | `/cases/{case}/agents/{agent}` | JSON gồm `version` hiện tại, `engine`, `model` (tùy chọn; trống hoặc `null` dùng model mặc định của engine; chỉ chữ, số và `. _ - : / @ [ ]`, không bắt đầu bằng `-`) và `persona` có các trường `name`, `role`, `tone`, `objective`, `instructions` |
| `GET` | `/cases/{case}/agents/{agent}/versions` | Lịch sử persona |
| `POST` | `/cases/{case}/agents/{agent}/restore` | JSON gồm `version` hiện tại và `restore_version` cần khôi phục. Tạo một phiên bản mới |
| `GET`, `POST` | `/cases/{case}/inputs` | Liệt kê hoặc tải tệp qua multipart với trường `files`. Tối đa 20 tệp, 16 MiB mỗi tệp và 32 MiB mỗi yêu cầu |
| `POST` | `/cases/{case}/inputs/folders` | JSON gồm `path` tuyệt đối đến thư mục con trong `STUDIO_ATTACHMENT_ROOT` |
| `GET` | `/cases/{case}/inputs/{input}/preview` | Xem văn bản UTF-8 đến 256 KiB. Với thư mục gắn, thêm `?file=` là đường dẫn tương đối |
| `DELETE` | `/cases/{case}/inputs/{input}` | Gỡ đầu vào khỏi hồ sơ. Thư mục gốc được giữ trên máy |
| `GET` | `/engines` | Danh sách engine Studio đăng ký từ cấu hình `agent-ctl` |
| `GET` | `/models` | Model chọn được cho từng engine đã đăng ký (CN-54): `[{engine, models: [{id, label}]}]`. Claude: các bí danh `fable`, `opus`, `sonnet`, `haiku`. Codex: model hiện trong `~/.codex/models_cache.json` của tài khoản. Antigravity: chưa có danh sách. Lượt chạy truyền model qua `agent-ctl run --model` |
| `GET` | `/system` | Cấu hình đang dùng: đường dẫn `agent-ctl`, tệp cấu hình engine, sandbox, sandbox của lượt chạy (`run_sandbox`, luôn `bubblewrap`), thời gian chờ một lượt (`timeout_seconds`, tài liệu gấp 3, giới hạn `min_timeout_seconds`/`max_timeout_seconds`) và engine đã đăng ký |
| `PUT` | `/system` | JSON gồm `agent_ctl` (đường dẫn tuyệt đối đến tệp chạy được, ngoài thư mục dữ liệu Studio, phải liệt kê được engine) và `timeout_seconds` (30 đến 3600) (CN-53). Lượt chạy sau dùng giá trị mới; sandbox không tắt được |
| `GET` | `/auth` | Không cần khóa. `password_set` cho biết đã có mật khẩu chưa |
| `POST` | `/auth/setup` | Không cần khóa. JSON gồm `setup_code` (mã truy cập) và `password`. Chỉ được khi chưa có mật khẩu (`409` nếu đã có). Trả `token`: khóa của phiên mới |
| `POST` | `/auth/login` | Không cần khóa. JSON gồm `password`. Trả `token`; sai trả `401`, sai 5 lần liền trả `429` trong 60 giây |
| `PUT` | `/auth/password` | JSON gồm `current` (bắt buộc khi đã có mật khẩu) và `password`. Đăng xuất mọi phiên khác, trả khóa phiên mới |
| `POST` | `/auth/logout` | Xóa phiên đang dùng |
| `POST` | `/engines/{engine}/check` | Kiểm tra engine sẵn sàng: Claude, Codex được hỏi một câu thử (`agent-ctl engines --test`) trong thư mục trống, xóa ngay sau đó; Antigravity chỉ chạy kiểm tra đăng nhập, không gửi câu hỏi. Trả `ready`, `detail`, `seconds`. Mỗi lúc một lượt kiểm tra, lượt thứ hai nhận `409` |

Khóa và mật khẩu trong nội dung hiển thị (tài liệu, hội thoại, bản yêu cầu, xem trước đầu vào, tiến trình) được thay bằng `[đã che]` khi trả về. Studio che chuỗi bí mật đã biết (mã truy cập, `redact_secrets`, biến môi trường dạng khóa), dạng khóa quen thuộc (`sk-…`, `ghp_…`, …) và giá trị kiểu `password: …` khi trông giống khóa. Bản lưu gốc không đổi.

## Hội thoại và bản yêu cầu

| Phương thức | Đường dẫn | Nội dung |
|---|---|---|
| `GET` | `/cases/{case}/conversation` | Tin nhắn, lượt đang trả lời (`turn`), bản yêu cầu mới nhất và phiên bản đã xác nhận |
| `POST` | `/cases/{case}/messages` | JSON gồm `text` và `attachments` (ID đầu vào đã tải lên). Cần `Idempotency-Key`. Trả `202` cùng lượt chạy |
| `GET`, `POST` | `/cases/{case}/requirements` | Mọi phiên bản, hoặc sửa tay với `base_version` và `content` |
| `POST` | `/cases/{case}/requirements/{version}/confirm` | Xác nhận phiên bản mới nhất |

Mỗi tin nhắn tạo đúng một lượt `agent-ctl run`. Studio ghi ảnh chụp hội thoại vào `conversation/<run>/` (chỉ đọc) và nhận hai tệp `tra-loi.md`, `yeu-cau.md`. `yeu-cau.md` phải đủ sáu mục `##` và không lặp mã `YC-n`; sai thì lượt chuyển `failed` kèm lý do trong `problem`, không lưu gì, và có thể chạy lại. Trong lúc đang soạn, gửi tin, sửa và xác nhận trả `409`.

Nếu lượt trả lời quá thời gian, Studio giữ tin nhắn đã gửi. Nút **Thử lại** tạo lượt mới để trả lời tin nhắn đó. Đổi thời gian chờ mỗi lượt trên màn Hệ thống (hoặc `STUDIO_TIMEOUT_SECONDS` khi chưa lưu trên màn đó).

## Quy trình viết tài liệu

Sau khi xác nhận bản yêu cầu, một lần bấm **Chạy** tạo lần lượt các bước trong quy trình của hồ sơ (mặc định Phân tích nghiệp vụ rồi Phương án chiến lược), rồi cho Reviewer chấm tất cả. Hồ sơ không có bước viết nào xong ngay khi bạn xác nhận yêu cầu.

| Phương thức | Đường dẫn | Nội dung |
|---|---|---|
| `GET` | `/cases/{case}/progress` | Phiên bản yêu cầu đã xác nhận và từng bước: trạng thái, agent, lượt chạy, phiên bản tài liệu mới nhất; lượt chấm (`review`), được quyết định chưa (`decidable`), quyết định cũ đã hết hiệu lực chưa (`decision_expired`) |
| `POST` | `/cases/{case}/workflow/run` | JSON `{"from": null}` chạy từ bước chưa xong (hoặc chỉ cho Reviewer chấm nếu tài liệu đã đủ), hoặc tên một bước (`"analysis"`, `"strategy-2"`, …) để chạy lại từ bước đó. Cần `Idempotency-Key` |
| `GET` | `/cases/{case}/documents/{step}` | Mọi phiên bản tài liệu của bước, mới nhất trước, kèm người viết (`author`, `engine`), báo cáo Reviewer và quyết định của bạn |
| `POST` | `/cases/{case}/workflow/revise` | JSON gồm `step` và `note` (lý do, tối đa 4.000 ký tự) để viết lại bước đó. Cần `Idempotency-Key` |
| `POST` | `/cases/{case}/workflow/decision` | JSON `{"accept": true}` chấp nhận hoặc `false` bỏ cả bộ tài liệu. Chỉ được khi mọi tài liệu đã mới nhất và không có lượt đang chạy |

Mỗi bước là một lượt `agent-ctl run`, thời gian chờ gấp ba `STUDIO_TIMEOUT_SECONDS`. Agent đọc bản yêu cầu đã xác nhận và tài liệu của các bước đứng trước mà bước được chọn đọc (`inputs`) trong `conversation/<run>/` (chỉ đọc) cùng `inputs/`. Studio chỉ lưu tài liệu khi đủ mục bắt buộc, nhắc đủ mã `YC`, có 2 đến 3 phương án (bước chiến lược) và, ở bước phân tích, mọi khối `mermaid` là lưu đồ nhỏ đã đóng khối, không có `click` hay `%%{ }%%`; sai thì bước cần bạn xử lý, lý do nằm trong `problem`. Xong một bước, bước kế tiếp tự vào hàng đợi. Bước có `pause` chỉ giữ quy trình khi bản của nó còn mới (chưa bước nào sau nó được viết và Reviewer chưa chấm nó), nên viết lại sau đó chạy thẳng; lúc đang giữ, `GET /cases/{case}/progress` trả `held: true` cho bước ấy và bạn có thể yêu cầu sửa. Dừng, lỗi, hết hạn mức hoặc bản yêu cầu đã xác nhận bị đổi giữa chừng đều làm quy trình đứng lại.

### Nghiệm thu

Tầng một là kiểm tra tự động ở trên: tài liệu không qua thì không được lưu và Reviewer không chạy. Tài liệu mô tả mã nguồn (Kiến trúc, Thiết kế kỹ thuật) bị chấm thêm tiêu chí Khớp mã. Tầng hai là một lượt `agent-ctl run` riêng của Reviewer, đọc bản chụp chỉ đọc và ghi `bao-cao.json`. Reviewer chỉ chấm từng tiêu chí; Studio tự kết luận đạt khi mọi tiêu chí đạt và không thiếu gì. Báo cáo lưu trong SQLite, gắn với đúng phiên bản tài liệu và mã băm SHA-256. Báo cáo hỏng hoặc lượt chấm lỗi thì tài liệu ở trạng thái **Chưa nghiệm thu**.

Bản chưa đạt được viết lại theo nhận xét, tối đa `max_fixes` của bước (mặc định `STUDIO_REVIEW_FIXES`) lần cho mỗi bước kể từ lần bạn bấm chạy, sau đó chờ bạn. Bạn là người quyết định cuối. Tài liệu có phiên bản mới thì quyết định cũ hết hiệu lực.

Trạng thái bước được suy ra từ lượt chạy, tài liệu, báo cáo và quyết định: `waiting`, `queued`, `running`, `done`, `in_review`, `unreviewed`, `passed`, `changes_requested`, `accepted`, `rejected`, `stale`, `needs_user`, `paused_quota`, `interrupted`, `cancelled`. Tài liệu viết theo bản yêu cầu cũ hoặc theo bước trước đã đổi là `stale`; bản cũ vẫn được giữ. Mỗi mẫu tài liệu khai báo một lần trong `src/workflow.rs`.

## Theo dõi lượt chạy

| Phương thức | Đường dẫn | Nội dung |
|---|---|---|
| `GET` | `/cases/{case}/runs` | Lượt chạy trong hồ sơ, mới nhất trước |
| `GET` | `/cases/{case}/runs/{run}` | Trạng thái, thời điểm, mã thoát, persona đã dùng và vị trí chờ nếu có |
| `POST` | `/cases/{case}/runs/{run}/cancel` | Dừng lượt. Yêu cầu dừng đang xử lý trả về `cancel_requested` |
| `POST` | `/cases/{case}/runs/{run}/resume` | Tạo lượt mới từ yêu cầu cũ. Cần tiêu đề `Idempotency-Key` |
| `GET` | `/cases/{case}/runs/{run}/events` | Luồng SSE gửi sự kiện `state` và `log`. Gửi `Last-Event-ID` để nhận log sau dòng cuối đã đọc |
| `GET` | `/cases/{case}/runs/{run}/logs?after=0` | Một trang log sau dòng `after`, kèm `more`. Giao diện web dùng đường dẫn này |

Quy trình gọi `Studio::enqueue_run` để giao việc; hội thoại dùng cùng hàng đợi. Mỗi hồ sơ chạy một lượt và các lượt còn lại chờ theo thứ tự đến. Mã chống gửi trùng có phạm vi trong hồ sơ. Gửi lại cùng mã và cùng nội dung nhận lại ID cũ. Nội dung khác với mã đã dùng trả về HTTP `409`.

Log được che trước khi lưu. Studio che mã truy cập, giá trị khóa trong biến môi trường, chuỗi trong `security.redact_secrets` và các mẫu thông tin đăng nhập phổ biến. Mỗi lượt lưu tối đa 256 KiB hoặc 4.000 dòng log kèm một thông báo khi đạt giới hạn. Luồng SSE dùng cùng xác thực với API và đóng khi đã gửi xong trạng thái cuối cùng.

Khi server khởi động lại, lượt đang chạy hoặc xếp hàng trước đó chuyển sang `interrupted`. Studio kiểm tra danh tính tiến trình và dọn phần còn chạy trước khi nhận việc mới. Chạy tiếp tạo lượt mới với persona đang chọn của agent và liên kết về lượt cũ. Studio dùng thông tin chẩn đoán của CLI để tách `quota_exhausted` và `needs_login`. Mã 69 thiếu thông tin được lưu là `auth_or_quota`.


Ghi persona với phiên bản cũ hoặc sửa đầu vào khi hồ sơ đang chạy trả về HTTP `409`. SQLite là nguồn dữ liệu chính cho các phiên bản persona. Studio ghi `profile.json` theo từng agent, từng phiên bản và giữ thêm bản chụp cho mỗi lượt chạy.

## Kiểm tra

```bash
cargo fmt --manifest-path server/Cargo.toml -- --check
cargo clippy --manifest-path server/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path server/Cargo.toml --locked
STUDIO_TEST_AGENT_CTL="$HOME/.cargo/bin/agent-ctl" \
  cargo test --manifest-path server/Cargo.toml --locked --test milestone_one -- --ignored
```

Bài cuối gọi `agent-ctl` và Bubblewrap thật với engine giả lập. Nó kiểm tra nạp persona, đọc thư mục gắn, ghi kết quả và quyền chỉ đọc của `inputs/`. Các bài khác kiểm tra migration, chống gửi trùng, đọc lại luồng log, dừng cả tiến trình con và mở lại Studio sau khi tiến trình server bị tắt đột ngột. Hội thoại được kiểm tra trong `tests/conversation.rs`, quy trình trong `tests/workflow.rs`, đều với engine giả lập. Giao diện web kiểm tra bằng `(cd web && npm test && npm run build)`.
