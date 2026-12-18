# Kế hoạch triển khai AgentWorkspace

Nghiệp vụ đã chốt nằm ở [`BUSINESS.md`](BUSINESS.md), danh sách chức năng `CN-xx` ở [`FUNCTIONS.md`](FUNCTIONS.md). Kế hoạch này chỉ nói cách làm. Tài liệu lệch nhau thì thứ tự ưu tiên là BUSINESS → FUNCTIONS → PLAN.

## Mục tiêu bản đầu

Một mình chủ dự án dùng, trên web. Bạn tạo một **hồ sơ tư vấn**, đưa tài liệu cần thiết vào, trò chuyện với **Người tiếp nhận** cho tới khi xác nhận bản tóm tắt yêu cầu. Studio chạy tiếp quy trình nhiều bước: **Phân tích nghiệp vụ → Phương án chiến lược → Reviewer chấm**. Cuối cùng bạn chấp nhận, yêu cầu sửa hoặc bỏ. Tắt trình duyệt hay khởi động lại Studio vẫn mở lại được hội thoại, tài liệu và trạng thái.

## Kiến trúc

- `web/` dùng React, TypeScript và Vite. `server/` dùng Rust và Axum, phục vụ cả web lẫn API trên `127.0.0.1`.
- Tuzygent là chương trình bên ngoài. Server gọi binary `agent-ctl` theo đường dẫn cấu hình, truyền từng tham số trực tiếp. Bản đầu dùng `agent-ctl run` (mỗi lượt hội thoại và mỗi bước quy trình là một lượt `run`) và `agent-ctl engines`. Được phép sửa `tuzygent/` khi cần; server vẫn chỉ phụ thuộc giao diện CLI công khai.
- **Studio tự điều phối quy trình.** Không dùng `agent-ctl run-workflow` hay `rig` ở bản đầu: chúng chưa nạp persona riêng cho từng bước và có giới hạn thời gian cố định. Mỗi bước là một lượt `run` với persona của agent phụ trách; Studio giữ thứ tự, điểm dừng chờ người và việc trả về sửa.
- **Hội thoại do Studio giữ.** CLI không có lệnh trò chuyện nhiều lượt. Mỗi lượt, Studio ghi toàn bộ hội thoại và bản tóm tắt yêu cầu hiện tại vào thư mục làm việc, rồi giao cho Người tiếp nhận đọc và trả lời. Câu trả lời và bản tóm tắt mới được Studio đọc lại từ file đầu ra.
- **Antigravity là một lựa chọn engine của Studio.** Theo [điều khoản](https://antigravity.google/terms) và [FAQ](https://antigravity.google/docs/faq/) của Google (đọc ngày 2026-12-11), **được phép** gọi `agy` nguyên bản ở chế độ không giao diện (`agy -p`) như một công cụ hoặc agent con từ chương trình khác. **Cấm:**
  - dùng token đăng nhập Antigravity trong phần mềm khác;
  - sửa hoặc lách runtime của `agy`;
  - dùng `agy` như một proxy mô hình thô cho vòng lặp agent bên ngoài;
  - chia sẻ, gộp hoặc bán lại tài khoản cho nhiều người.

  Studio truyền cùng một `--engines-config` cho `agent-ctl engines` và `agent-ctl run`. Cấu hình mẫu [studio.toml](spike/moc-0/cau-hinh/studio.toml) chọn Claude mặc định và cho phép chọn Antigravity. Khi chạy, Studio truyền `--engine` theo lựa chọn của từng agent. Với Antigravity, Studio gọi `run --single-step` trong sandbox Bubblewrap để `agy` tự làm trọn việc. Tuzygent chỉ gắn thư mục đăng nhập riêng vào sandbox Antigravity và giao việc trọn vẹn khi cần lập kế hoạch hoặc chạy lại một bước.

  Người dùng đăng nhập bằng [script dành cho Studio](spike/moc-0/dang-nhap-agy-sandbox.sh). Khi chọn Antigravity, Studio kiểm tra đăng nhập bằng script với `--status` trước khi giao việc. Nếu `agy` báo chưa đăng nhập, Studio hiển thị hướng dẫn đăng nhập và chờ người dùng chạy lại.

## Dữ liệu và persona

- SQLite của Studio lưu hồ sơ, hội thoại, quy trình, lượt chạy, trạng thái, phiên bản tài liệu và kết quả duyệt. Hồ sơ persona do Studio quản lý là nguồn chính cho danh tính, vai trò, giọng điệu và chỉ dẫn.
- **Đội Tư vấn mặc định:** Người tiếp nhận, Chuyên viên phân tích nghiệp vụ, Chuyên viên chiến lược, Reviewer. Mỗi agent có ID ổn định và `profile.json` riêng. Tạo từ mẫu hay nhân bản thì sao chép hồ sơ, cấp ID mới.
- Mỗi lượt chạy lưu bản chụp persona đã dùng, truyền `--agent-id` và `--persona-path` trỏ tới bản chụp. ID trong tham số và trong hồ sơ phải khớp.
- **Mỗi hồ sơ tư vấn là một workspace** do Studio tạo, gồm:
  - `inputs/`: tài liệu bạn đưa vào. Agent chỉ đọc. Thư mục dự án ngoài (ví dụ một repo) được gắn ở chế độ chỉ đọc.
  - `conversation/`: hội thoại và `yeu-cau.md` (bản tóm tắt yêu cầu có mã `YC-n`).
  - `outputs/<bước>/v<n>/`: tài liệu từng bước theo phiên bản, không ghi đè bản cũ.
  - `reviews/`: báo cáo Reviewer, gắn với phiên bản tài liệu và mã băm của file.
- SQLite, cấu hình và khóa của Studio nằm **ngoài** mọi workspace để agent không đọc hay sửa được.
- Bộ nhớ `memory/MEMORY.md` và `memory/scratchpad.md` của Tuzygent có phạm vi workspace, tức là theo từng hồ sơ. Học bài riêng theo persona là việc sau bản đầu.

## Quy trình và trạng thái

- **Định nghĩa quy trình** là danh sách bước. Mỗi bước có: agent phụ trách, đầu vào (yêu cầu đã xác nhận, tài liệu bước trước), mẫu tài liệu đầu ra với các mục bắt buộc, có điểm dừng chờ bạn hay không. Quy trình một bước dùng cùng định nghĩa.
- **Quy trình mặc định:** Trao đổi → ★ Bạn xác nhận yêu cầu → Phân tích nghiệp vụ → Phương án chiến lược → Reviewer → ★ Bạn quyết định.
- **Trạng thái bước:** `waiting`, `queued`, `running`, `needs_user`, `in_review`, `changes_requested`, `passed`, `accepted`, `rejected`, `paused_quota`, `cancelled`, `interrupted`, `stale` (đầu vào đã đổi, cần làm lại).
- **Trạng thái lượt chạy** (một lần gọi `agent-ctl`): `queued`, `running`, `cancel_requested`, `succeeded`, `failed`, `cancelled`, `interrupted`, `quota_exhausted`.
- Reviewer chưa đạt: trả về bước tương ứng kèm lý do, tự sửa tối đa 2 lần (cấu hình được), sau đó chuyển `needs_user`.
- Yêu cầu đã xác nhận bị sửa: các bước sau nó chuyển `stale`; kết quả duyệt cũ hết hiệu lực.

## Các mốc thực hiện

### 0. Xác minh hợp đồng CLI

- Ghi nhận bản `agent-ctl` dùng để kiểm thử. Trong workspace tạm, xác minh: cách nhận persona, stdout/stderr, mã thoát khi thành công hay thất bại, `--timeout`, cách dừng cả cây tiến trình.
- Xác minh **một lượt hội thoại** bằng `run`: agent đọc được file hội thoại, ghi câu trả lời và `yeu-cau.md` vào đúng chỗ. Đo thời gian mỗi lượt với engine thật; nếu quá chậm cho trò chuyện, ghi lại để chọn engine nhanh hơn cho Người tiếp nhận.
- Xác minh **lỗi hết hạn mức**: engine báo gì, mã thoát nào, để Studio phân biệt được `quota_exhausted` với lỗi thường.
- Xác minh hành vi duyệt mặc định của `run`. Không dùng `--auto-approve`; Studio tự nghiệm thu.
- Đã có: CLI nạp đúng hai hồ sơ persona riêng qua `persona-inspect`.
- **Kết quả (2026-12-11, `agent-ctl 0.2.0` a800fdb):** xem [`spike/moc-0/BAO-CAO.md`](spike/moc-0/BAO-CAO.md). Chặn trước Mốc 3: engine `claude` dựng sẵn không ghi được file mà vẫn thoát 0; một lượt hội thoại mất 3 đến 4 phút; agent ghi được vào `inputs/` và `tuzygent.toml`. Mã thoát 0 không bảo đảm có kết quả, `--timeout` chỉ tính từng lần gọi engine, cả lượt tự chạy lại tối đa 3 lần, hết hạn mức chỉ nhận ra bằng chữ.
- **Vòng 2 (2026-12-11, sau khi sửa `tuzygent/`):** cả 3 chỗ chặn đã gỡ. Studio gọi `run` với `--engines-config` (ngoài workspace), `--single-step`, `--verify`, `--readonly-path inputs`, `--max-retries 0`, `--summary-json`. Một lượt hội thoại thật mất 36,7 s. Mã thoát: 0 xong, 1 lỗi, 2 sai tham số/persona/cấu hình, 3 chờ duyệt, 69 hết hạn mức (`quota_exhausted`), 124 hết giờ, 130 bị hủy; dòng cuối stdout `TUZYGENT_RUN_SUMMARY {json}`. Studio vẫn tự nghiệm thu và giữ đồng hồ riêng (một lần gọi có thể kéo tới khoảng 2 lần `--timeout`). Chi tiết ở mục "Vòng 2" của báo cáo.

### 1. Hồ sơ, đội và tài liệu đầu vào

- API và SQLite có migration. Tạo, liệt kê hồ sơ tư vấn; cài đội Tư vấn mặc định; đọc và sửa persona từng agent (kiểm tra định dạng, ghi nguyên tử, phát hiện hai lần sửa cùng phiên bản).
- Đưa tài liệu vào `inputs/` bằng tải lên, gắn thư mục ngoài ở chế độ chỉ đọc. Từ chối đường dẫn và symlink trỏ ra ngoài.
- Bộ chạy CLI: Studio tự chọn executable, workspace, tham số. Mỗi lượt có ID riêng; mỗi hồ sơ chỉ một lượt ghi tại một thời điểm.
- **Kết quả:** [backend Mốc 1](server/README.md) đã có API hồ sơ và quy trình mặc định, persona theo phiên bản, tải lên và gắn thư mục chỉ đọc. Bộ chạy kiểm tra đầu ra và lưu trạng thái trong SQLite. Đã kiểm chứng bằng `agent-ctl` và Bubblewrap thật với engine giả lập. Giao diện và hội thoại nằm ở các mốc sau.

### 2. Vòng đời lượt chạy

- Chống gửi trùng: gửi lại cùng yêu cầu sau lỗi mạng trả về lượt đã tạo; cùng mã cho yêu cầu khác thì báo xung đột.
- Đọc stdout/stderr liên tục, giới hạn lượng lưu, che bí mật, gửi qua SSE. Kết nối lại thì nhận lại trạng thái và phần log còn thiếu. Lượt chạy thuộc server: đóng tab không hủy.
- Chạy CLI trong nhóm tiến trình riêng. Dừng thì diệt cả nhóm và chỉ báo đã dừng khi mọi tiến trình con đã thoát.
- Ghi lượt đang chạy kèm mã lần khởi động server. Khởi động lại thì đánh dấu `interrupted`, dọn tiến trình sót, chờ bạn chạy lại.
- Hết hạn mức: chuyển `quota_exhausted`, bước chuyển `paused_quota`, nút **Chạy tiếp** chạy lại đúng bước đó.
- Xác thực API và luồng sự kiện, kiểm tra `Origin` và `Host`.
- **Kết quả:** [backend Mốc 2](server/README.md#theo-dõi-lượt-chạy) đã lưu hàng đợi và mã chống gửi trùng trong SQLite, phát lại log đã che qua SSE, dừng cả cây tiến trình CLI và đánh dấu lượt gián đoạn khi khởi động lại. Bộ chạy nhận trạng thái hết hạn mức và cho chạy tiếp từ yêu cầu cũ. Việc hiển thị `paused_quota` trên từng bước quy trình thuộc Mốc 4.

### 3. Trò chuyện với Người tiếp nhận

- Màn hình hội thoại: bạn gửi tin, Studio tạo một lượt `run` cho Người tiếp nhận, hiện câu trả lời và bản `yeu-cau.md` cập nhật ở khung bên.
- Người tiếp nhận ghi nhận điều đã chốt, giữ mã `YC-n` và ghi chi tiết có thể quyết sau vào **Câu hỏi mở**. Mỗi lượt chỉ hỏi tối đa một câu nếu cần câu trả lời để tiếp tục.
- Nút **Xác nhận yêu cầu** chốt một phiên bản `yeu-cau.md` làm đầu vào cho các bước sau. Trao đổi tiếp sau khi chốt tạo phiên bản mới và đánh dấu `stale` các bước sau.
- **Kết quả (2026-12-16):** xong hội thoại, bản yêu cầu (sửa tay, so sánh, xác nhận) và giao diện `web/` đầu tiên; xem [server/README.md](server/README.md). Đã chạy 2 lượt thật với engine `claude` (45 và 51 giây, đúng mẫu); engine Antigravity chưa thử cho hội thoại. Đánh dấu `stale` chuyển sang Mốc 4 vì chưa có bước nào chạy. Mã `YC-n` ổn định nhờ chỉ dẫn cho agent và bảng so sánh, Studio chưa chặn cơ học việc đổi nghĩa một mã.

### 4. Bộ điều phối quy trình nhiều bước

- Lưu định nghĩa quy trình; chạy các bước theo thứ tự; dừng ở điểm chờ bạn; chạy tiếp khi bạn bấm.
- Mỗi bước tạo tài liệu theo mẫu trong `outputs/<bước>/v<n>/`. Đầu vào mỗi bước là bản chụp chỉ đọc của yêu cầu đã xác nhận, tài liệu bước trước và `inputs/`.
- Màn hình tiến trình: các bước, trạng thái, agent đang làm, log, nút Dừng và Chạy tiếp.
- **Kết quả (2026-12-16):** xong hai bước Phân tích nghiệp vụ và Phương án chiến lược, màn hình Tiến trình, Dừng, Chạy tiếp và chạy lại từ một bước. Đã thử bằng engine `claude` trên dữ liệu giả: hai bước xong trong khoảng 3 phút. Khác kế hoạch: mỗi phiên bản tài liệu lưu trong SQLite (tệp gốc của lượt chạy ở `outputs/<run>/`), không ghi vào `outputs/<bước>/v<n>/`, vì agent ghi được vào workspace. Studio đã kiểm tra đủ mục bắt buộc, số phương án và mã `YC` trước khi lưu; Reviewer và quyết định của bạn ở Mốc 5. Sửa định nghĩa quy trình (CN-20) chưa có.

### 5. Nghiệm thu hai tầng

- **Kiểm tra tự động trước:** file đầu ra tồn tại, đọc được, đủ các mục bắt buộc của mẫu; mọi mã `YC-n` đã xác nhận đều được nhắc tới ít nhất một lần.
- **Reviewer sau:** một lượt `run` riêng, đọc bản chụp chỉ đọc, chấm từng tiêu chí (đủ yêu cầu, không mâu thuẫn, không bịa số liệu, câu hỏi mở được nêu), ghi báo cáo vào `reviews/` gắn với phiên bản và mã băm.
- Chưa đạt thì trả về sửa theo quy tắc ở trên. Reviewer lỗi, hết giờ hoặc báo cáo không hợp lệ thì ghi **Chưa nghiệm thu**.
- **Bạn quyết định cuối:** Chấp nhận, Yêu cầu sửa (bắt buộc ghi lý do, tạo phiên bản mới), hoặc Bỏ. Tài liệu đổi sau khi duyệt thì kết quả duyệt cũ hết hiệu lực.
- **Kết quả (2026-12-16):** xong hai tầng nghiệm thu và quyết định của bạn. Sau khi viết xong, một lượt Reviewer chấm mọi tài liệu chưa chấm; bản chưa đạt được viết lại tối đa 2 lần (`STUDIO_REVIEW_FIXES`) rồi chờ bạn. Khác kế hoạch: báo cáo lưu trong SQLite kèm phiên bản và mã băm SHA-256, không ghi vào `reviews/`, vì agent ghi được vào workspace. So sánh hai phiên bản tài liệu (CN-38) chưa có.

### 6. Giao diện và kiểm chứng bản đầu

- Sáu màn hình theo `BUSINESS.md` mục 6: Hồ sơ tư vấn, Trò chuyện, Tiến trình, Tài liệu (đọc Markdown, so sánh hai phiên bản), Đội và persona, Tài liệu đầu vào.
- Tích hợp bản build web với backend, hướng dẫn chạy local, cấu hình đường dẫn `agent-ctl`, kiểm thử qua API lẫn giao diện.
- **Kết quả (2026-12-16):** đủ sáu màn hình; danh sách hồ sơ có trạng thái, tìm theo tên và lọc; màn Tài liệu đọc và so sánh hai phiên bản (CN-38). Đã chạy trọn luồng từ web với engine `claude` và dữ liệu giả: tạo hồ sơ, tải tệp và gắn thư mục, chat 3 lượt, xác nhận, chạy quy trình, Reviewer chấm đạt, yêu cầu sửa, so sánh, chấp nhận. Bố cục đã xem ở bề rộng điện thoại (375px). Còn thiếu so với bản đầu: sửa định nghĩa quy trình (CN-20), tổng quan hồ sơ (CN-03), đổi tên, lưu trữ, xóa hồ sơ (CN-04, CN-05), xem truy vết YC (CN-39), bộ đếm trên tiêu đề tab (CN-55).
- **Bổ sung (2026-12-16):** xong phần còn thiếu. Màn **Tổng quan** gom yêu cầu đã xác nhận, việc chờ bạn, tiến trình, tài liệu mới nhất và truy vết `YC-n` (CN-03, CN-39); ở đó cũng đổi tên, lưu trữ, bỏ lưu trữ và xóa hẳn hồ sơ khi gõ lại đúng tên (CN-04, CN-05). Xóa bị chặn khi có lượt đang chạy và không đụng thư mục gắn từ máy. Màn **Quy trình** (CN-20) bật, tắt, đổi thứ tự hai bước có sẵn, chọn agent cho từng bước và Reviewer, đặt điểm dừng sau một bước và thêm mục bắt buộc riêng. Mỗi bước đọc yêu cầu và tài liệu của các bước đứng trước. Studio báo số hồ sơ chờ bạn trên đầu trang và tiêu đề tab, danh sách ghi rõ việc đang chờ (CN-55). Giới hạn: chưa tạo được bước mới với mẫu tài liệu riêng, lưu quy trình thành mẫu (CN-21) làm sau, xem mục Mẫu bên dưới; Trao đổi luôn ở đầu, Reviewer luôn ở cuối. Đã kiểm tra bằng kiểm thử tự động và trên Studio đang chạy với một hồ sơ thử, rồi xóa hồ sơ đó.
- **Soát lại theo demo (2026-12-18):** so từng màn ở 375px và 1440px, sáng và tối, với `demo/index.html`. Đã sửa: đầu trang Tổng quan có nhãn trạng thái và nút Đổi tên mở hộp thoại; thẻ Lưu trữ hoặc xóa và hộp thoại Xóa hẳn đúng chữ và nút đỏ của demo; cỡ chữ tiêu đề và khoảng đệm thẻ theo demo; màn Đội không còn tràn ngang trên điện thoại; bảng lịch sử cuộn ngang thay vì bóp chữ; dấu `*` của ô bắt buộc ở màn Mẫu nằm cùng dòng. Tổng quan và danh sách hồ sơ giờ đếm đủ mọi bước như màn Tiến trình (thêm Reviewer và Bạn quyết định; danh sách cần trường `reviewed` mới của máy chủ). Đổi tên hoặc lưu trữ cập nhật ngay menu trái và đường dẫn trên cùng. Cố ý khác demo: xóa hẳn vẫn bắt gõ lại tên hồ sơ. Chưa thử trên điện thoại thật.
- **Chọn model cho từng agent (CN-54, 2026-12-18):** `agent-ctl run --model` (Tuzygent, từ chối tên lạ hoặc bắt đầu bằng `-`, không dùng chung với `[model_routing]`). Studio lưu `model` theo phiên bản persona và mẫu đội (migration 009), truyền `--model` khi chạy, ghi model vào lịch sử lượt chạy. Màn Đội và Mẫu có ô Model cạnh Engine: Mặc định của engine, danh sách theo engine (`GET /api/models`), hoặc nhập tên khác. Đã thử Claude thật với `haiku` (chạy được) và tên sai (Claude báo lỗi model). Antigravity chưa có danh sách vì chưa đăng nhập.

## Tiêu chí nghiệm thu

- Từ web: tạo hồ sơ, đưa một tài liệu vào, trò chuyện ít nhất ba lượt, xác nhận yêu cầu, chạy hết quy trình mặc định và nhận được bản phân tích nghiệp vụ, bản phương án chiến lược, báo cáo Reviewer. Không cần gõ lệnh nào.
- Mỗi bước chạy đúng persona theo ID; sửa persona Chuyên viên chiến lược không ảnh hưởng các agent khác; mỗi lượt giữ bản chụp hồ sơ đã dùng.
- Dùng CLI giả để kiểm tra lặp lại được: thành công, thất bại, timeout, hủy, hết hạn mức, Reviewer đạt, chưa đạt hai lần rồi chờ bạn, Reviewer lỗi, yêu cầu đổi sau khi xác nhận (các bước sau thành `stale`). Chạy ít nhất một hồ sơ trọn vẹn với engine thật trong sandbox.
- Tài liệu thiếu mục bắt buộc hoặc bỏ sót mã yêu cầu thì không được gửi sang Reviewer và hiện rõ lý do.
- Gửi lại khi mất mạng vẫn chỉ một lượt; tải lại trang thấy đủ hội thoại, log, trạng thái; Dừng được xác nhận bằng việc mọi tiến trình con đã thoát; khởi động lại server giữa lượt cho `interrupted` và giữ lịch sử.
- API từ chối yêu cầu không xác thực, `Origin` sai, đường dẫn ra ngoài workspace. Agent không ghi được vào `inputs/` và không đọc được SQLite hay cấu hình Studio. Chuỗi bí mật dùng trong bài kiểm tra không xuất hiện trong log lưu hay log gửi lên trình duyệt.
- Backend và frontend qua kiểm tra định dạng, phân tích tĩnh, kiểm thử và build. Nếu có sửa `tuzygent/`, CI của nó cũng phải đạt.
- **Nghiệm thu bản đầu (2026-12-17):** đối chiếu từng chức năng "Bản đầu" trong `FUNCTIONS.md` và các tiêu chí trên với mã và kiểm thử. Đã vá bốn chỗ hụt: che khóa, mật khẩu trong tài liệu, hội thoại, bản yêu cầu và xem trước đầu vào (CN-56, trước đây chỉ che trong log); hiện giờ bắt đầu và thời gian chạy của từng lượt (CN-23); màn **Hệ thống** hiện cấu hình `agent-ctl` và nút kiểm tra engine nào sẵn sàng (CN-53); lịch sử tài liệu ghi agent và engine viết từng bản (CN-37). Nút kiểm tra phát hiện Codex không chạy được ngoài kho git, nên `tuzygent/` thêm `--skip-git-repo-check` cho Codex (CI đạt trừ kiểm tra định dạng, vốn đã lỗi sẵn ở các tệp khác). Tiêu chí đã có kiểm thử: luồng trọn vẹn với engine thật (Claude, hồ sơ "Auto Agent"), các tình huống CLI giả, chặn mục thiếu, chống gửi trùng, dừng, khởi động lại, từ chối xác thực và `Origin`, agent không ghi được `inputs/` và không đọc được SQLite (bài kiểm tra với `agent-ctl` thật và Bubblewrap). Còn mở lúc đó: lưu quy trình thành mẫu (CN-21) và sửa mẫu đội (CN-50), nay đã xong (mục Mẫu bên dưới); Antigravity chưa đăng nhập; tài khoản Codex hết credit nên chưa chạy thật được.
- **Mẫu (2026-12-17):** xong CN-21 và CN-50. Màn **Mẫu** sửa đội mặc định cho hồ sơ mới (persona, engine, đưa về bản gốc) và liệt kê, xóa các quy trình đã lưu. Màn **Quy trình** của hồ sơ có nút lưu quy trình đã lưu thành mẫu; mẫu ghi agent theo vai trò, nên hồ sơ mới dùng đội của chính nó. Khi tạo hồ sơ, bạn chọn mẫu quy trình hoặc quy trình mặc định. Hồ sơ chép mẫu lúc tạo, nên sửa hay xóa mẫu không đổi hồ sơ đã có (migration `007_templates.sql`). Đã kiểm tra bằng kiểm thử tự động và trên Studio đang chạy với hai hồ sơ thử, rồi xóa chúng và đưa mẫu về như cũ.
- **Đối chiếu lại (2026-12-17): bản đầu chưa xong.** Hai lần nghiệm thu trên chỉ so mã với danh sách chức năng, không so với bản demo đã duyệt (`demo/index.html`), và bỏ qua vài chức năng "Bản đầu" mới làm một phần. Đợt này đã sửa:
  - khung giao diện theo demo (thanh bên có điều hướng trong hồ sơ, đường dẫn trang, chuông "Chờ bạn", giao diện tối, bộ biểu tượng);
  - danh sách hồ sơ: hộp thoại tạo hồ sơ, tìm cả mô tả, nhóm lọc có số đếm, thẻ có chấm tiến độ từng bước (API trả thêm `steps`);
  - màn Tổng quan theo bố cục demo;
  - màu trạng thái theo demo;
  - màn Trò chuyện theo demo: ảnh đại diện, bong bóng có giờ, vạch "Bạn đã xác nhận bản yêu cầu vN" trong hội thoại, mã YC tô màu, khung soạn tin có kẹp tệp, bản yêu cầu chia mục với thẻ YC (đánh dấu "mới / đổi" so với bản đã xác nhận), câu hỏi mở có nút Trả lời, nhãn "Đang dùng làm đầu vào".

  Còn thiếu, làm theo thứ tự:
  1. ~~Trò chuyện theo demo~~ (xong 2026-12-17).
  2. ~~Tiến trình, Tài liệu, Đầu vào, Đội theo demo~~ (xong 2026-12-17):
     - *Tiến trình:* thanh bước dọc, mỗi bước ghi agent, persona vN, engine, giờ chạy, lần chấm và số lần tự sửa; log luôn hiện; khung Hàng đợi; bảng lịch sử lượt chạy (API `runs` trả thêm `step` và `engine` của persona đã dùng); nút "Sửa quy trình".
     - *Tài liệu:* danh sách gồm cả bản yêu cầu; thanh quyết định Chấp nhận, Yêu cầu sửa, Bỏ; các thẻ Đọc, Lịch sử, So sánh, Truy vết YC, Nghiệm thu; mục lục; "Tải cả gói"; phần đọc trải hết bề ngang.
     - *Đầu vào:* ô kéo thả, nhãn "Chỉ đọc với agent", bảng nguồn, dung lượng, thời gian, quyền; hộp thoại gắn thư mục, xem file, xác nhận gỡ.
     - *Đội:* danh sách agent có ảnh đại diện, form persona theo demo, "Lưu thành vN+1" (chỉ bật khi có thay đổi), "Về bản mặc định" (điền lại từ Mẫu đội, chưa lưu), bảng phiên bản persona có cột Thay đổi tự suy ra từ hai bản liền nhau.
  3. ~~Chức năng hụt so với `FUNCTIONS.md`~~ (xong 2026-12-17):
     - *CN-20:* thêm, đổi tên, xóa, đổi thứ tự bước (tối đa 12); mỗi bước chọn agent, mẫu tài liệu đầu ra, các bước đứng trước được đọc, điểm dừng, mục riêng. Quy trình không có bước viết nào hợp lệ: hồ sơ xong khi bạn xác nhận yêu cầu. Bước mới được đặt tên `analysis-2`, `strategy-2`… (migration 008).
     - *CN-26:* số lần tự sửa 0 đến 5 cho từng bước, ngay trên màn Quy trình; mẫu quy trình giữ cả tên bước, đầu vào và số lần tự sửa.
     - *CN-52:* đăng nhập bằng mật khẩu (Argon2), phiên 30 ngày, khóa 60 giây sau 5 lần sai, vẫn chặn theo Origin và Host. Mã truy cập cũ là mã cài đặt, chỉ dùng được đến khi có mật khẩu.
     - *CN-53:* sửa đường dẫn `agent-ctl` và giới hạn mỗi lượt (30 đến 3600 giây) trên màn Hệ thống, lưu trong SQLite. Sandbox khóa ở Bubblewrap, không có lựa chọn "Không dùng" như demo (CN-56 và điều khoản Antigravity).

  Những phần của demo chỉ để trình bày, không phải tính năng: chip mã CN, bản đồ chức năng, mục "Sau bản đầu", chọn kịch bản.

## Sau bản đầu

1. ~~**Học bài theo persona:** từ tài liệu bạn đã chấp nhận, đề xuất bài học cho đúng agent; bạn duyệt, từ chối hoặc thu hồi. Chỉ bài học đã duyệt được nạp cho đúng persona.~~ Xong (CN-51, 2026-12-18):
   - *Lưu ở đâu:* bảng `lessons` trong SQLite của Studio, theo từng agent (migration 010). Không dùng `agent-ctl memory`, vì bộ nhớ đó nằm trong workspace mà agent ghi được, nên agent có thể tự thêm bài học chưa duyệt.
   - *Rút bài học:* bạn bấm "Rút bài học" ở màn Đội cho agent đã viết tài liệu bạn chấp nhận. Một lượt chạy riêng (`runs.lessons`, hiện là "Rút bài học" ở Tiến trình) đọc các tài liệu đó, nhận xét trên các bản cũ và các bài bạn đã từ chối hoặc thu hồi, rồi đề xuất tối đa 3 bài. Studio bỏ bài trống, bài trùng và cắt khoảng trắng thừa.
   - *Duyệt:* thẻ Bài học ở màn Đội: duyệt (sửa lời được), từ chối, thu hồi, duyệt lại, xóa. Tổng quan và chuông báo số bài chờ duyệt. Mỗi agent tối đa 20 bài đang dùng.
   - *Nạp:* bài đã duyệt được ghi vào `core_values` trong `profile.json` của đúng agent khi chạy; bản chụp của từng lượt giữ lại bài đã dùng. Bài học không tăng phiên bản persona.
   - *Mẫu đội:* "Chép vào Mẫu đội" đưa bài đã duyệt vào mẫu (bảng `template_lessons`); hồ sơ mới nhận sẵn ở trạng thái đã duyệt. Màn Mẫu liệt kê và gỡ được.
   - *Đã kiểm tra:* kiểm thử tự động với CLI giả; trên Studio đang chạy với Claude `haiku` thật trên hai hồ sơ thử: rút, sửa rồi duyệt, từ chối, chép vào mẫu, hồ sơ mới nhận bài từ mẫu, lượt sau của agent chiến lược có bài học còn agent phân tích thì không. Màn Đội và Mẫu ở 375px và desktop, sáng và tối. Đã xóa hồ sơ thử và bài học thử. Phần đưa bài đã từ chối vào ngữ cảnh mới chỉ kiểm bằng CLI giả.
2. **Xuất tài liệu:** HTML, PDF hoặc Word. Bỏ qua theo yêu cầu của bạn (2026-12-18). ~~Sơ đồ quy trình trong bản phân tích~~ xong (2026-12-18):
   - Bản phân tích có khối ```` ```mermaid ```` ở hai mục quy trình khi đủ thông tin. Studio chỉ nhận `flowchart`/`graph` đã đóng khối, tối đa 4.000 byte, không có `click` hay `%%{ }%%`.
   - Màn Tài liệu vẽ sơ đồ thành ảnh `data:` nên giữ nguyên CSP; thư viện Mermaid chỉ tải khi có sơ đồ; khối không đọc được thì hiện nguyên văn.
   - Đã kiểm tra: kiểm thử tự động; một hồ sơ Tư vấn với Claude `haiku` thật (hai sơ đồ, Reviewer chấm Đạt); Chrome ở 1440px sáng, tối và 375px.
3. **Thông báo Telegram một chiều** khi có bước chờ bạn. Để sau theo yêu cầu của bạn (2026-12-18).
4. **Đội khác:** ~~Marketing, Social~~ xong (CN-57, 2026-12-18):
   - *Đội là gì:* mỗi đội có Intake, các vai viết riêng và Reviewer. Tư vấn: Phân tích, Chiến lược. Marketing: Thị trường, Chiến dịch. Social: Thị trường, Kênh nội dung. Đội khai báo trong `server/src/teams.rs`; ba mẫu tài liệu mới `thi-truong`, `chien-dich`, `kenh-noi-dung`.
   - *Dữ liệu:* migration 011 thêm `cases.team` (hồ sơ cũ là Tư vấn), bỏ ràng buộc vai trò cố định, và tách mẫu đội, bài học mẫu, mẫu quy trình theo đội. Hồ sơ chỉ dùng được mẫu quy trình của đúng đội.
   - *Giao diện:* hộp "Tạo hồ sơ" chọn đội và quy trình (mặc định của đội hoặc mẫu đã lưu của đội đó); nhãn đội trên thẻ hồ sơ và đầu hồ sơ; màn Mẫu có chip chọn đội.
   - *Đã kiểm tra:* kiểm thử tự động với CLI giả (chạy trọn Marketing và Social đến Đạt); diễn tập migration trên bản sao DB thật rồi nâng cấp DB thật có sao lưu; một hồ sơ Marketing chạy với Claude `haiku` thật đến Reviewer chấm Đạt cả hai bước (sửa lỗi lời nhắc Reviewer ghi cứng tên bước `analysis`); giao diện ở 375px và desktop, sáng và tối. Đã xóa hồ sơ thử. Ngày 2026-12-18: một hồ sơ Social chạy với Claude `haiku` thật (trả lời 28 s, hai bước viết và chấm 193 s), Reviewer chấm Đạt cả Thị trường và Kênh nội dung; diễn lại migration 011 trên bản sao dữ liệu trước nâng cấp không mất dòng nào (hồ sơ cũ thành Tư vấn).
   - *Đội Phần mềm (CN-58, 2026-12-18):* BA, Product Owner, Solution Architect, Tech Lead, PM viết tài liệu, đọc mã chỉ đọc; không viết hay sửa mã. Thiết kế: `docs/superpowers/specs/2026-12-18-doi-phan-mem-design.md`.
     Đã kiểm tra (2026-12-18, Claude `haiku` thật): ba hồ sơ chạy đủ năm tài liệu (gắn bản sao `server/`; hệ thống mới; hệ thống cũ chỉ tả bằng lời), không bước nào quá giờ, lượt lâu nhất 369 s. Hai hồ sơ được chấm Đạt cả năm; hồ sơ hệ thống mới dừng chờ người vì Backlog và Kế hoạch bỏ sót phía chủ tiệm. Đường dẫn tệp được dẫn đều có thật, trừ một tệp kiểm thử mà tài liệu ghi là đề xuất. Hồ sơ hệ thống mới ghi đúng câu «Chưa có mã nguồn», hồ sơ hệ thống cũ không ghi câu đó mà nói rõ chưa đọc mã. Một lần Yêu cầu sửa tại điểm dừng Backlog chạy đúng và vẫn đứng chờ. Chrome 1440px sáng, tối và 375px: thanh ở điểm dừng, sơ đồ Kiến trúc, màn Mẫu, hộp tạo hồ sơ. Sau đó rà soát độc lập tìm ra và đã sửa ba lỗi ở điểm dừng (thanh không hiện lại sau khi yêu cầu sửa; điểm dừng bước cuối ghi nhầm Reviewer đã chấm Đạt; Reviewer chấm hỏng thì mất nút quyết định); các sửa này mới kiểm bằng kiểm thử tự động. Chi phí đáng lưu ý: Reviewer bắt sửa một bản đầu thì mọi bản sau viết lại, hồ sơ có mã mất khoảng 50 phút.
   - *Để sau:* Software (Developer, Reviewer code) cần agent viết mã và quyền ghi repo, ngoài phạm vi Studio hiện tại; Audio, Video cần công cụ xử lý media. Chia sẻ và nhân bản mẫu đội chưa làm.
5. Repo liên kết có quyền ghi, đồ thị tri thức: xét khi có nhu cầu.

## Nguồn tham khảo

- [Nghiệm thu kết quả và phát hiện file thay đổi trong Javis OS](https://github.com/blogminhquy/javis-os/blob/838ea70c983f2f94307168ab07bb11d76cb4e122/server/team_acceptance.py#L469-L574)
- [Đóng gói mẫu đội trong Javis OS](https://github.com/blogminhquy/javis-os/blob/838ea70c983f2f94307168ab07bb11d76cb4e122/server/team_bundle.py#L1-L17)
- [Lệnh quản lý bộ nhớ persona của Tuzygent](tuzygent/crates/agent-cli/src/commands/memory.rs)
