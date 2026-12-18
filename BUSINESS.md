# Phân tích nghiệp vụ AgentWorkspace

> Trạng thái: **đã chốt theo trả lời của chủ dự án ngày 11/12/2026**. `PLAN.md` và demo đi theo tài liệu này. Chỗ nào ghi **[Mặc định]** là lựa chọn của nhóm khi bạn chưa nói, bạn đổi được.

## 1. Sản phẩm là gì

Một **văn phòng tư vấn AI riêng của bạn, chạy trên web**. Bạn đóng vai khách hàng: kể nhu cầu, trả lời câu hỏi, nhận lại bản phân tích nghiệp vụ và phương án chiến lược đã được kiểm duyệt.

Không phải công cụ viết code. Đội Software (Developer, Reviewer code) lùi về sau bản đầu.

## 2. Các quyết định đã chốt

| # | Câu hỏi | Trả lời | Hệ quả cho thiết kế |
|---|---|---|---|
| 1 | Ai dùng | Chỉ bạn | Một tài khoản, chạy trên máy bạn. Không phân quyền, không nhiều khách |
| 2 | Nỗi đau chính | Có quy trình, dễ dùng | Bạn không cần biết lệnh, tham số hay tên agent. Màn hình dẫn từng bước |
| 3 | Việc chính | Trao đổi với khách (là bạn), phân tích yêu cầu, đưa phương án chiến lược và phân tích nghiệp vụ | Đội đầu tiên là **đội Tư vấn**. Cần **hội thoại nhiều lượt**, không chỉ giao một lệnh |
| 4 | Nền tảng | Web | Làm Studio web, không mở rộng Tuzygent Desktop |
| 5 | Một hay nhiều bước | Nhiều bước, và một bước là trường hợp riêng của nhiều bước | Thiết kế **quy trình nhiều bước ngay từ bản đầu**. Việc một bước là quy trình có một bước |
| 6 | Ai duyệt | Reviewer duyệt trước, bạn quyết định cuối | Hai tầng: Reviewer chấm, rồi bạn bấm Đạt |
| 7 | Chi phí | Không cần quản lý. Hết hạn mức thì dừng | Không làm trần chi phí hay bảng thống kê. Chỉ cần nhận ra lỗi hết hạn mức, dừng gọn, cho chạy tiếp sau |
| 8 | Dữ liệu | Đưa vào những gì cần thiết | Mỗi hồ sơ có chỗ để bạn đưa tài liệu, file, thư mục dự án vào (chỉ đọc). Dữ liệu ở lại trên máy bạn |

## 3. Đội Tư vấn mặc định

| Agent | Việc | Đầu ra |
|---|---|---|
| **Người tiếp nhận** | Trò chuyện với bạn, hỏi khi cần để đi tiếp và ghi riêng điểm có thể chốt sau | Bản tóm tắt yêu cầu, mỗi yêu cầu có mã (`YC-1`, `YC-2`, …) |
| **Chuyên viên phân tích nghiệp vụ** | Phân tích quy trình hiện tại và mong muốn, tác nhân, quy tắc, dữ liệu, ca sử dụng | Bản phân tích nghiệp vụ, ghi rõ mỗi phần đáp ứng mã yêu cầu nào |
| **Chuyên viên chiến lược** | Đưa 2–3 phương án, so sánh được mất, đề xuất một phương án | Bản phương án chiến lược |
| **Reviewer** | Soát đủ, đúng, không mâu thuẫn, không bịa số liệu | Báo cáo duyệt theo từng tiêu chí, kèm lý do |

Mỗi agent có persona riêng như `PLAN.md` đã chốt. Bạn sửa được vai trò, giọng, chỉ dẫn của từng người.

## 4. Quy trình mặc định

```
1. Tạo hồ sơ tư vấn ──► đưa tài liệu, thư mục cần thiết vào (nếu có)
2. Trao đổi với Người tiếp nhận ──► nhiều lượt hỏi đáp
3. ★ Bạn xác nhận bản tóm tắt yêu cầu
4. Phân tích nghiệp vụ
5. Phương án chiến lược
6. Reviewer chấm từng tài liệu
      ├─ Đạt ─────────────► 7
      └─ Chưa đạt ─► trả về bước tương ứng kèm lý do, tự sửa tối đa 2 lần [Mặc định]
                     vẫn chưa đạt ─► chờ bạn quyết
7. ★ Bạn quyết định: Chấp nhận / Yêu cầu sửa (ghi lý do) / Bỏ
```

★ là điểm dừng chờ bạn. Bạn bỏ bớt, thêm hay đổi thứ tự bước được. Quy trình một bước (ví dụ chỉ hỏi đáp rồi tóm tắt) dùng cùng cơ chế.

Bạn có thể **chen vào giữa chừng**: hỏi thêm Người tiếp nhận, đổi yêu cầu. Khi bản tóm tắt yêu cầu đổi, các tài liệu đã làm sau nó bị đánh dấu **cần làm lại**.

## 5. Quy tắc nghiệp vụ

| Chủ đề | Quy tắc |
|---|---|
| Truy vết | Mọi kết luận trong bản phân tích và phương án phải dẫn về mã yêu cầu hoặc tài liệu bạn đưa vào. Reviewer kiểm tra yêu cầu nào chưa được trả lời |
| Không bịa | Số liệu không có nguồn phải ghi "chưa kiểm chứng". Câu hỏi chưa có trả lời phải đưa vào mục **Câu hỏi mở**, không tự đoán |
| Duyệt | Reviewer chỉ đề xuất. Chỉ bạn bấm Chấp nhận. Reviewer lỗi hoặc hết giờ thì ghi **Chưa nghiệm thu** |
| Thay đổi sau duyệt | Tài liệu hoặc yêu cầu đổi sau khi duyệt thì kết quả duyệt cũ hết hiệu lực |
| Hết hạn mức model | Dừng bước đang chạy, giữ nguyên kết quả các bước trước, hiện **Tạm dừng: hết hạn mức**. Bạn bấm Chạy tiếp khi có lại hạn mức |
| Hành động ra ngoài | Agent không gửi, đăng, xóa hay thanh toán gì. Chỉ làm ra tài liệu |
| Tài liệu đưa vào | Agent chỉ đọc, không sửa. Thông tin bí mật (mật khẩu, khóa) bị che trong log |

## 6. Màn hình bạn cần

1. **Hồ sơ tư vấn:** danh sách, trạng thái từng hồ sơ (đang trao đổi, chờ bạn, đang phân tích, chờ duyệt, xong).
2. **Trò chuyện:** hội thoại với Người tiếp nhận, khung bên cạnh hiện bản tóm tắt yêu cầu đang hình thành.
3. **Tiến trình:** các bước của quy trình, bước nào đang chạy, chờ ai, nút Dừng và Chạy tiếp.
4. **Tài liệu:** đọc bản phân tích, phương án, báo cáo Reviewer. So sánh hai phiên bản.
5. **Đội và persona:** sửa từng agent, sửa quy trình mặc định.
6. **Tài liệu đầu vào:** đưa file, thư mục vào hồ sơ.

## 7. Thành công là khi

- Bạn mở web, kể nhu cầu, và đi hết quy trình **mà không phải gõ lệnh hay nhớ tên agent**.
- Bản tóm tắt yêu cầu bạn xác nhận phản ánh đúng ý bạn, ít phải sửa.
- Tài liệu qua Reviewer thì bạn chấp nhận được mà không phải viết lại phần lớn.
- Tắt trình duyệt, khởi động lại máy, mở lại vẫn thấy đủ hội thoại, tài liệu, trạng thái.

## 8. Ngoài phạm vi bản đầu

Đội Software và các ngành khác (Audio, Video, Marketing, Social), học bài theo persona, thông báo Telegram, xuất PDF/Word, sơ đồ tự sinh trong tài liệu, chia sẻ mẫu đội. Thứ tự làm sau ghi trong `PLAN.md`.
