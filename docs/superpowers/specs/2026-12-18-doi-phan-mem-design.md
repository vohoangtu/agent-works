# Thiết kế: đội Phần mềm (bộ tài liệu theo vai)

Ngày 2026-12-18. Trạng thái: **đã chốt** (2026-12-18).

## Mục đích

Sau bước phân tích nghiệp vụ, Studio viết tiếp bộ tài liệu của một đội làm phần mềm (PO, Solution Architect, Tech Lead, PM) để có đủ hồ sơ bắt tay vào xây hệ thống. Câu về mục đích là cách tôi hiểu; bạn sửa nếu khác.

Bạn đã chốt: dùng cho **cả hai** trường hợp (đã có mã nguồn, và chưa có mã), theo **cách A** (thêm một đội mới).

## Mục tiêu, không làm, thất bại

**Mục tiêu:** tạo hồ sơ chọn đội "Phần mềm" (`phan-mem`) và nhận năm tài liệu theo thứ tự, mỗi bản trả lời đủ các mã `YC-n` và đọc các bản trước, rồi Reviewer chấm và bạn quyết định.

**Không làm:** không viết hay sửa mã, không ghi vào repo. Đây không phải đội "Software (Developer, Reviewer code)" đang để sau. Không có màn tự soạn mẫu tài liệu. Hồ sơ Tư vấn đã tạo không chuyển sang đội này.

**Coi là thất bại nếu:** tài liệu mô tả sai mã đang có, hoặc bịa hiện trạng khi không có mã, dù vẫn qua kiểm tra tự động.

## Ràng buộc từ Studio hiện tại

- Tài liệu thiếu một mục bắt buộc hoặc thiếu một mã `YC-n` thì bước dừng chờ bạn. Mọi mục phải viết được cả khi không có mã nguồn.
- Tên bước và tên vai là **một từ, không có gạch nối**: tên bước được tách ở dấu `-` (`analysis-2`), và quy trình mặc định lấy vai trùng tên bước. Tên tệp được phép có gạch nối.
- Hai mục cuối của mọi mẫu là `Truy vết YC`, `Câu hỏi mở` (mục riêng của chủ dự án chèn trước hai mục này).
- Mỗi tài liệu là một lượt chạy, giới hạn gấp 3 thời gian chờ (mặc định 15 phút). Reviewer chấm mọi tài liệu chưa chấm trong **một** lượt, cùng giới hạn.
- Thư mục mã gắn vào hồ sơ được mount chỉ đọc ở `inputs/<id>/`.
- Studio không sinh sẵn chỉ dẫn riêng cho từng hồ sơ; khác biệt có mã / không có mã do hướng dẫn trong mẫu quyết định.

## Đội và quy trình mặc định

`Trao đổi → ★ xác nhận → Phân tích → Backlog ★ → Kiến trúc ★ → Thiết kế kỹ thuật → Kế hoạch → Reviewer → ★ bạn quyết định`

| Vai (slot = tên bước) | Tài liệu | Tệp |
|---|---|---|
| `analysis` BA | Phân tích nghiệp vụ (mẫu hiện có, kèm sơ đồ) | `phan-tich.md` |
| `backlog` PO | Backlog sản phẩm | `backlog.md` |
| `architecture` Solution Architect | Kiến trúc giải pháp | `kien-truc.md` |
| `design` Tech Lead | Thiết kế kỹ thuật | `thiet-ke-ky-thuat.md` |
| `plan` PM | Kế hoạch dự án | `ke-hoach-du-an.md` |

Cùng với Người tiếp nhận và Reviewer như mọi đội. Các vai đọc mọi tài liệu đứng trước.

**Điểm dừng sau Backlog và sau Kiến trúc**, bật sẵn; hồ sơ muốn chạy một mạch thì tắt ở màn Quy trình (đã có). Cần thêm:

- Tại điểm dừng, màn Tài liệu có nút **Yêu cầu sửa** kèm ghi chú (API `revise` đã nhận ghi chú; hiện nút chỉ hiện khi mọi bước đã xong). Chưa có Chấp nhận hay Bỏ ở chỗ dừng.
- Chỉ dừng **lần đầu** bước đó có tài liệu. Các lần viết lại sau (theo Reviewer, theo bạn, do bản trước đổi) chạy tiếp, không dừng.
- Yêu cầu sửa tại chỗ dừng thì viết lại đúng bản đó rồi vẫn đứng chờ bạn bấm chạy tiếp, vì bạn đang xem nó.
- Điểm dừng do bạn đặt ở hồ sơ đội khác cũng theo cùng hành vi này.

Lúc dừng Reviewer chưa chấm, nên bạn là người kiểm tra duy nhất.

## Mục bắt buộc của bốn mẫu mới

Mọi mẫu kết thúc bằng `Truy vết YC`, `Câu hỏi mở`.

- **Backlog:** Mục tiêu sản phẩm và người dùng · Phạm vi bản đầu (trong và ngoài) · Backlog (bảng: mã `US-n`, việc người dùng cần, mức ưu tiên, mã `YC`) · User story và tiêu chí chấp nhận · Thứ tự phát hành.
- **Kiến trúc:** Bối cảnh và ràng buộc · Hiện trạng hệ thống · Các phương án (2 đến 3, mỗi phương án một `### `) · Đề xuất và lý do · Kiến trúc đề xuất · Dữ liệu và tích hợp · Yêu cầu phi chức năng.
- **Thiết kế kỹ thuật:** Hiện trạng mã · Thành phần và trách nhiệm · Giao diện và mô hình dữ liệu · Chia việc (bảng: việc, mã `US`, phụ thuộc, cỡ) · Chiến lược kiểm thử · Triển khai và quay lui.
- **Kế hoạch dự án:** Phạm vi và mục tiêu · Mốc và lịch · Nguồn lực và vai trò · Phụ thuộc · Rủi ro và cách xử lý · Cách theo dõi.

Kiến trúc là mẫu so sánh phương án, nên Reviewer chấm thêm tiêu chí "So sánh được mất".

## Có mã và không có mã

Hướng dẫn của mẫu Kiến trúc và Thiết kế kỹ thuật:

- Trong `inputs/` có cây mã nguồn: đọc nó, mô tả hiện trạng, **dẫn đường dẫn tệp** cho mỗi nhận định, tách rõ phần giữ, phần đổi, phần thêm.
- Không có mã nhưng nguồn (yêu cầu, tài liệu tải lên, bản phân tích) mô tả một hệ thống đang chạy: mục hiện trạng tả theo các nguồn đó, dẫn nguồn, nói rõ chưa đọc mã. *(tôi quyết)*
- Không có mã và không có hệ thống cũ: mục hiện trạng ghi "Chưa có mã nguồn: hệ thống làm mới.", thiết kế từ đầu, không bịa tên tệp.
- Khi đọc mã, bỏ qua thư mục sinh ra khi build và thư viện tải về (`target/`, `node_modules/`, `dist/`, `vendor/`, `.git/`). *(tôi quyết)*
- Không chép khóa, mật khẩu hay nội dung `.env` vào tài liệu.

BA, PO, PM cũng được đọc `inputs/` như hiện nay.

Reviewer chấm Kiến trúc và Thiết kế kỹ thuật thêm tiêu chí **Khớp mã**: nhận định về mã có sẵn phải đúng với tệp được dẫn; không có mã thì không được dẫn tệp. *(tôi quyết, vì sai hiện trạng là thất bại chính)*

Mã `US-n` chỉ để đọc, Studio không kiểm chéo giữa các tài liệu. *(tôi quyết)*

## Sơ đồ

Đề xuất: mẫu Kiến trúc được vẽ sơ đồ như mẫu phân tích (lưu đồ `flowchart`/`graph`, cùng giới hạn). Việc kiểm tra sơ đồ ở máy chủ chuyển từ "chỉ mẫu phân tích" thành thuộc tính của mẫu.

## Người đọc

Lời giao việc và lời chấm đang viết "cho khách hàng" và "tài liệu tư vấn". Đề xuất: giữ nguyên, không tách theo đội.

## Các cách đã xét

- **A. Đội mới (đã chọn):** ít thay đổi nhất, không đụng đội Tư vấn; hồ sơ cũ không nối tiếp được.
- **B. Mở rộng đội Tư vấn:** hồ sơ cũ viết tiếp được; đội Tư vấn nặng lên và phải bổ sung vai cho hồ sơ cũ.
- **C. Tự định nghĩa vai và mẫu trên giao diện:** linh hoạt nhất; lớn hơn nhiều, trong khi chưa biết mẫu nào đúng.

## Chỗ phải sửa

- Máy chủ: `review.rs` (tiêu chí Khớp mã), `workflow.rs` (`Kind`, `ALL`, bốn mẫu, cờ sơ đồ), `teams.rs` (đội, vai, điểm dừng mặc định), `templates.rs` (bước mặc định).
- Điểm dừng: `workflow.rs` (`continue_after`, `revise`), `teams.rs`, `templates.rs`; `web/src/documents/DocumentsScreen.tsx`.
- Web: `api.ts` (`Kind`, nhãn đội), `progress/status.ts`, `templates/summary.ts`, `team/TeamScreen.tsx`.
- Tài liệu: `server/README.md`, `FUNCTIONS.md` (mã chức năng riêng), `PLAN.md` mục 4.
- Không cần migration (migration 011 đã bỏ ràng buộc tên vai); kiểm lại trên cơ sở dữ liệu mới.

## Nghiệm thu

1. **Làm sớm nhất:** gắn một bản sao `server/` của chính dự án này, đã bỏ `target/` (bản gốc khoảng 6 GB), vào một hồ sơ thử, chạy trọn đội bằng Claude `haiku`, đo thời gian từng bước. Nếu quá giờ, báo bạn trước khi chỉnh.
2. Một hồ sơ hệ thống mới, không gắn mã, chạy đến Reviewer; mục hiện trạng ghi đúng câu "Chưa có mã nguồn". Một hồ sơ chỉ tả hệ thống cũ bằng lời thì không được ghi câu đó.
3. Ở hồ sơ có mã, soát tay năm đường dẫn tệp được dẫn: tệp phải tồn tại.
4. Kiểm thử tự động: mọi tên bước đọc lại được; đội mới chạy đến Đạt với CLI giả; hai điểm dừng hoạt động.

## Rủi ro

- Reviewer chấm năm tài liệu dài cùng một repo trong một lượt có thể quá giờ.
- Chưa engine thật nào được thử đọc một repo.
- Gắn thư mục mã thì engine đọc được cả `.env` và khóa trong đó; Studio chỉ che khi hiển thị, theo các dạng đã biết. Nên gắn bản sao đã bỏ bí mật.
- Sửa bản đầu (ví dụ Phân tích) theo Reviewer có thể làm các bản sau phải viết lại, theo cơ chế hiện có.

## Để người làm quyết định

Lời persona từng vai, câu chữ hướng dẫn trong mẫu, nhãn và màu ảnh đại diện.

## Mẫu tài liệu

Bạn chưa đưa mẫu riêng, nên dùng các mục ghi ở trên; đổi sau bằng cách sửa mẫu trong mã.
