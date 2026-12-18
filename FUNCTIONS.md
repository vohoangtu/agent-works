# Phân tích chức năng AgentWorkspace

> Đi từ [`BUSINESS.md`](BUSINESS.md) (nghiệp vụ đã chốt) xuống danh sách chức năng hệ thống. [`PLAN.md`](PLAN.md) nói cách làm và thứ tự làm. Ba tài liệu lệch nhau thì thứ tự ưu tiên là BUSINESS → FUNCTIONS → PLAN.
>
> Ký hiệu: **CN-xx** là mã chức năng. **Ưu tiên:** `Bản đầu` hoặc `Sau`. **[Mặc định]** là lựa chọn của nhóm ở chỗ nghiệp vụ chưa nói, đổi được.

## 1. Tác nhân

| Tác nhân | Là ai | Làm gì với hệ thống |
|---|---|---|
| **Bạn** | Chủ dự án, người dùng duy nhất, đóng vai khách hàng | Tạo hồ sơ, đưa tài liệu, trò chuyện, xác nhận yêu cầu, quyết định cuối, sửa đội và quy trình |
| **Agent** | Người tiếp nhận, Chuyên viên phân tích nghiệp vụ, Chuyên viên chiến lược, Reviewer, chạy qua `agent-ctl run` | Đọc đầu vào, ghi tài liệu đầu ra vào thư mục được cấp |
| **Bộ điều phối** | Phần server của Studio | Gọi agent theo quy trình, giữ trạng thái, kiểm tra tự động, khôi phục sau sự cố |

## 2. Phân rã chức năng

```
AgentWorkspace
├── M1 Hồ sơ tư vấn ............ CN-01 → CN-05
├── M2 Tài liệu đầu vào ........ CN-06 → CN-10
├── M3 Trò chuyện và yêu cầu ... CN-11 → CN-18
├── M4 Quy trình ............... CN-19 → CN-27
├── M5 Lượt chạy agent ......... CN-28 → CN-35
├── M6 Tài liệu đầu ra ......... CN-36 → CN-40
├── M7 Nghiệm thu .............. CN-41 → CN-46
├── M8 Đội và persona .......... CN-47 → CN-51
└── M9 Hệ thống ................ CN-52 → CN-58
```

## 3. Danh sách chức năng

### M1. Hồ sơ tư vấn

Mỗi hồ sơ là một việc tư vấn, có workspace riêng trên đĩa.

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-01 | Tạo hồ sơ | Nhập tên và mô tả ngắn. Hệ thống tạo workspace, gán đội Tư vấn và quy trình mặc định, mở ngay màn hình Trò chuyện | Bản đầu |
| CN-02 | Danh sách hồ sơ | Xem mọi hồ sơ với trạng thái (mục 6), thời điểm cập nhật, việc đang chờ bạn. Lọc theo trạng thái, tìm theo tên | Bản đầu |
| CN-03 | Tổng quan hồ sơ | Một trang gồm: yêu cầu đã xác nhận, tiến trình các bước, tài liệu mới nhất, việc đang chờ bạn | Bản đầu |
| CN-04 | Đổi tên, lưu trữ hồ sơ | Lưu trữ thì ẩn khỏi danh sách chính, vẫn mở lại được | Bản đầu |
| CN-05 | Xóa hồ sơ | Xóa hẳn hồ sơ và workspace, phải xác nhận lại. Không xóa được khi đang có lượt chạy | Bản đầu |

### M2. Tài liệu đầu vào

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-06 | Tải file lên | Kéo thả nhiều file vào `inputs/`. Giữ tên gốc, ghi thời điểm và dung lượng | Bản đầu |
| CN-07 | Gắn thư mục ngoài | Chọn một thư mục trên máy (ví dụ repo dự án) để agent đọc. Chỉ đọc, không chép | Bản đầu |
| CN-08 | Xem, gỡ tài liệu đầu vào | Liệt kê, xem nhanh file văn bản, gỡ khỏi hồ sơ | Bản đầu |
| CN-09 | Đính kèm trong tin nhắn | File gửi kèm tin nhắn tự vào `inputs/` và được nhắc trong hội thoại **[Mặc định]** | Bản đầu |
| CN-10 | Bảo vệ đầu vào | Agent không ghi được vào `inputs/` và thư mục gắn ngoài. Từ chối đường dẫn, symlink trỏ ra ngoài | Bản đầu |

### M3. Trò chuyện và yêu cầu

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-11 | Gửi tin nhắn | Bạn gõ tin, có thể đính kèm file. Tin được lưu ngay, kể cả khi agent chưa trả lời | Bản đầu |
| CN-12 | Người tiếp nhận trả lời | Bộ điều phối tạo một lượt chạy cho Người tiếp nhận với toàn bộ hội thoại, tài liệu đầu vào và bản yêu cầu hiện tại. Hiện trạng thái "đang soạn" trong lúc chờ | Bản đầu |
| CN-13 | Bản tóm tắt yêu cầu | Khung bên cạnh hội thoại hiện `yeu-cau.md`, cập nhật sau mỗi lượt trả lời. Mỗi yêu cầu có mã `YC-n` không đổi qua các phiên bản | Bản đầu |
| CN-14 | Câu hỏi mở | Người tiếp nhận ghi những điểm còn chưa rõ thành danh sách. Trong hội thoại, mỗi lượt hỏi tối đa một câu nếu cần câu trả lời để đi tiếp | Bản đầu |
| CN-15 | Sửa tay yêu cầu | Bạn sửa trực tiếp bản tóm tắt. Mỗi lần sửa tạo phiên bản mới **[Mặc định]** | Bản đầu |
| CN-16 | Xác nhận yêu cầu | Chốt một phiên bản làm đầu vào cho các bước sau. Chưa xác nhận thì không chạy được bước phân tích | Bản đầu |
| CN-17 | Đổi yêu cầu sau xác nhận | Trao đổi tiếp hoặc sửa tay tạo phiên bản mới. Khi bạn xác nhận phiên bản mới, các bước đã làm chuyển `stale` (cần làm lại) | Bản đầu |
| CN-18 | So sánh phiên bản yêu cầu | Xem `YC` nào được thêm, sửa, bỏ giữa hai phiên bản | Bản đầu |

### M4. Quy trình

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-19 | Quy trình mặc định | Trao đổi → ★ Xác nhận → Phân tích nghiệp vụ → Phương án chiến lược → Reviewer → ★ Bạn quyết định | Bản đầu |
| CN-20 | Sửa quy trình | Thêm, bớt, đổi thứ tự bước. Mỗi bước chọn: agent, đầu vào (yêu cầu, tài liệu bước nào), mẫu tài liệu đầu ra, có điểm dừng chờ bạn hay không. Quy trình một bước hợp lệ | Bản đầu |
| CN-21 | Quy trình riêng cho hồ sơ | Sửa quy trình trong một hồ sơ không ảnh hưởng hồ sơ khác. Có thể lưu thành mẫu mới **[Mặc định]** | Bản đầu |
| CN-22 | Chạy quy trình | Sau khi xác nhận yêu cầu, bấm Chạy. Bộ điều phối chạy lần lượt từng bước, dừng ở điểm ★ | Bản đầu |
| CN-23 | Theo dõi tiến trình | Màn hình các bước: trạng thái, agent đang làm, thời gian, log trực tiếp | Bản đầu |
| CN-24 | Dừng | Dừng bước đang chạy. Chỉ báo "đã dừng" khi mọi tiến trình con đã thoát | Bản đầu |
| CN-25 | Chạy tiếp, chạy lại | Chạy tiếp từ bước bị dừng, tạm dừng hoặc gián đoạn. Chạy lại một bước bất kỳ và các bước sau nó | Bản đầu |
| CN-26 | Tự sửa khi Reviewer chưa đạt | Trả tài liệu về bước tương ứng kèm lý do của Reviewer, tối đa 2 lần (đổi được), sau đó chờ bạn | Bản đầu |
| CN-27 | Tạm dừng khi hết hạn mức | Nhận ra lỗi hết hạn mức của engine, chuyển bước sang `paused_quota`, giữ kết quả các bước trước, chờ bạn bấm Chạy tiếp | Bản đầu |

### M5. Lượt chạy agent (bên trong hệ thống)

Bạn không thao tác trực tiếp với lượt chạy, nhưng mọi chức năng ở M3, M4, M7 dựa vào đây.

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-28 | Gọi `agent-ctl run` | Chọn executable, workspace, engine, timeout từ cấu hình. Truyền `--agent-id`, `--persona-path` trỏ tới bản chụp persona của lượt | Bản đầu |
| CN-29 | Chuẩn bị đầu vào | Ghi hội thoại, yêu cầu đã xác nhận, tài liệu bước trước thành bản chụp chỉ đọc cho lượt chạy | Bản đầu |
| CN-30 | Thu đầu ra | Đọc file agent ghi vào thư mục đầu ra của lượt, lưu thành phiên bản mới, không ghi đè | Bản đầu |
| CN-31 | Log trực tiếp | Đọc stdout/stderr liên tục, che bí mật, đẩy lên web. Tải lại trang thấy lại phần đã có | Bản đầu |
| CN-32 | Hàng đợi | Mỗi hồ sơ một lượt ghi tại một thời điểm. Lượt sau chờ, hiện vị trí trong hàng | Bản đầu |
| CN-33 | Chống gửi trùng | Bấm hai lần hay gửi lại sau lỗi mạng vẫn chỉ tạo một lượt | Bản đầu |
| CN-34 | Phân loại kết quả | Thành công, thất bại, hết giờ, hủy, hết hạn mức, gián đoạn. Mỗi loại có thông báo dễ hiểu | Bản đầu |
| CN-35 | Khôi phục sau khởi động lại | Lượt đang chạy khi server tắt chuyển `interrupted`, dọn tiến trình sót, chờ bạn chạy tiếp | Bản đầu |

### M6. Tài liệu đầu ra

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-36 | Đọc tài liệu | Hiện Markdown dễ đọc, có mục lục. Ghi rõ phiên bản, bước, agent, trạng thái duyệt | Bản đầu |
| CN-37 | Lịch sử phiên bản | Mọi phiên bản của một tài liệu, ai làm, vì sao có bản mới (sửa theo Reviewer, theo bạn, yêu cầu đổi) | Bản đầu |
| CN-38 | So sánh hai phiên bản | Xem chỗ thêm, bớt giữa hai bản | Bản đầu |
| CN-39 | Truy vết yêu cầu | Từ một `YC-n` thấy các đoạn tài liệu trả lời nó; `YC` chưa được trả lời được đánh dấu | Bản đầu |
| CN-40 | Tải xuống | Tải file `.md` của một tài liệu hoặc cả gói tài liệu của hồ sơ | Bản đầu |

### M7. Nghiệm thu

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-41 | Kiểm tra tự động | Trước khi gửi Reviewer: file tồn tại, đọc được, đủ mục bắt buộc của mẫu (mục 5), mọi `YC` đã xác nhận được nhắc tới. Không qua thì hiện lý do, không gửi Reviewer | Bản đầu |
| CN-42 | Reviewer chấm | Lượt chạy riêng, đọc bản chụp chỉ đọc, chấm từng tiêu chí: đủ yêu cầu, không mâu thuẫn, không bịa số liệu, nêu câu hỏi mở, phương án có so sánh được mất | Bản đầu |
| CN-43 | Báo cáo duyệt | Kết quả từng tiêu chí kèm lý do và chỗ cần sửa, gắn với phiên bản và mã băm tài liệu | Bản đầu |
| CN-44 | Chưa nghiệm thu | Reviewer lỗi, hết giờ hoặc báo cáo sai định dạng thì ghi **Chưa nghiệm thu**, không coi là đạt | Bản đầu |
| CN-45 | Bạn quyết định | Chấp nhận, Yêu cầu sửa (bắt buộc ghi lý do, tạo lượt sửa), hoặc Bỏ. Quyết định được cả khi Reviewer chưa đạt | Bản đầu |
| CN-46 | Hết hiệu lực duyệt | Tài liệu hoặc yêu cầu đổi sau khi duyệt thì kết quả duyệt và quyết định cũ hết hiệu lực, hiện rõ trên giao diện | Bản đầu |

### M8. Đội và persona

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-47 | Xem đội | Danh sách agent của hồ sơ, vai trò, engine đang dùng | Bản đầu |
| CN-48 | Sửa persona | Sửa tên, vai trò, giọng, mục tiêu, chỉ dẫn của từng agent. Kiểm tra định dạng trước khi lưu. Chỉ ảnh hưởng agent đó | Bản đầu |
| CN-49 | Phiên bản persona | Mỗi lần sửa là một phiên bản. Mỗi lượt chạy ghi phiên bản đã dùng. Khôi phục bản cũ hoặc bản mặc định | Bản đầu |
| CN-50 | Mẫu đội | Đội Tư vấn mặc định dùng cho hồ sơ mới. Sửa mẫu không đổi hồ sơ đã có **[Mặc định]** | Bản đầu |
| CN-51 | Học bài theo persona | Đề xuất bài học từ tài liệu đã chấp nhận, bạn duyệt, chỉ nạp cho đúng agent | Sau |

### M9. Hệ thống

| Mã | Chức năng | Mô tả | Ưu tiên |
|---|---|---|---|
| CN-52 | Đăng nhập một người | Một mật khẩu cho chủ dự án. Chặn yêu cầu từ trang web khác (`Origin`, `Host`) | Bản đầu |
| CN-53 | Cấu hình `agent-ctl` | Đường dẫn binary, sandbox, timeout mặc định. Nút kiểm tra hiện engine nào sẵn sàng | Bản đầu |
| CN-54 | Chọn engine cho từng agent | Ví dụ Người tiếp nhận dùng engine nhanh để trò chuyện mượt, các bước phân tích dùng engine mạnh | Bản đầu |
| CN-55 | Báo việc chờ bạn | Dấu hiệu trên web (số đếm, tiêu đề tab) khi có bước chờ xác nhận, chờ quyết định, tạm dừng | Bản đầu |
| CN-56 | Che bí mật | Mật khẩu, khóa trong log và tài liệu hiển thị bị che | Bản đầu |
| CN-57 | Xuất HTML, PDF, Word; thông báo Telegram; đội ngành khác | Theo mục "Sau bản đầu" của `PLAN.md` | Sau |
| CN-58 | Đội Phần mềm | Phân tích nghiệp vụ → Backlog → Kiến trúc → Thiết kế kỹ thuật → Kế hoạch dự án. Đọc mã gắn vào hồ sơ (chỉ đọc), không viết mã. Dừng sau Backlog và Kiến trúc để bạn xem và yêu cầu sửa | Sau |

## 4. Luồng sử dụng chính

| Mã | Tình huống | Các bước | Chức năng dùng |
|---|---|---|---|
| UC-1 | Mở việc mới | Tạo hồ sơ → đưa tài liệu → trò chuyện vài lượt → sửa nhẹ bản yêu cầu → xác nhận | CN-01, 06, 11–16 |
| UC-2 | Chạy tới khi có kết quả | Bấm Chạy → phân tích → chiến lược → kiểm tra tự động → Reviewer đạt → bạn Chấp nhận → tải xuống | CN-22, 23, 28–30, 41–45, 40 |
| UC-3 | Reviewer chưa đạt | Reviewer chỉ ra thiếu `YC-4` → tự trả về sửa → lần 2 vẫn thiếu → chờ bạn → bạn Yêu cầu sửa kèm ghi chú | CN-26, 43, 45 |
| UC-4 | Bạn không hài lòng | Đọc bản phương án → Yêu cầu sửa "thêm phương án chi phí thấp" → có phiên bản mới → so sánh hai bản | CN-45, 37, 38 |
| UC-5 | Đổi yêu cầu giữa chừng | Quay lại trò chuyện → xác nhận yêu cầu mới → các bước cũ thành `stale` → chạy lại | CN-17, 18, 25 |
| UC-6 | Hết hạn mức | Bước chiến lược dừng `paused_quota` → hôm sau bấm Chạy tiếp → chạy đúng bước đó | CN-27, 25 |
| UC-7 | Tắt máy giữa chừng | Mở lại → bước đang chạy hiện `interrupted` → bấm Chạy tiếp | CN-35, 25 |
| UC-8 | Chỉnh agent | Sửa persona Chuyên viên chiến lược "luôn có phương án tối thiểu" → chạy lại bước → lượt mới ghi phiên bản persona mới | CN-48, 49, 25 |

## 5. Mẫu tài liệu đầu ra (mục bắt buộc)

Kiểm tra tự động (CN-41) dựa trên các mục này. Bạn sửa được mẫu trong quy trình (CN-20).

| Tài liệu | Mục bắt buộc |
|---|---|
| **Bản tóm tắt yêu cầu** `yeu-cau.md` | Bối cảnh · Mục tiêu · Danh sách yêu cầu `YC-n` · Ràng buộc · Ngoài phạm vi · Câu hỏi mở |
| **Phân tích nghiệp vụ** | Bối cảnh và mục tiêu · Tác nhân · Quy trình hiện tại · Quy trình mong muốn · Quy tắc nghiệp vụ · Dữ liệu chính · Ca sử dụng · Truy vết `YC` · Câu hỏi mở |
| **Phương án chiến lược** | Tóm tắt vấn đề · 2–3 phương án (mô tả, lợi ích, hạn chế, rủi ro, nguồn lực) · Bảng so sánh · Đề xuất và lý do · Bước tiếp theo · Truy vết `YC` · Câu hỏi mở |
| **Báo cáo Reviewer** | Tài liệu và phiên bản được chấm · Kết quả từng tiêu chí (đạt hay không, lý do) · `YC` chưa được trả lời · Chỗ cần sửa · Kết luận: Đạt / Chưa đạt |

## 6. Trạng thái hồ sơ

Hiện ở danh sách hồ sơ (CN-02), suy ra từ trạng thái các bước:

| Trạng thái | Khi nào |
|---|---|
| Đang trao đổi | Chưa có yêu cầu nào được xác nhận |
| Chờ bạn | Có bước ★, bước `needs_user`, `paused_quota` hoặc `interrupted` |
| Đang làm | Có bước đang chạy hoặc trong hàng đợi |
| Chờ duyệt | Reviewer đang chấm |
| Cần làm lại | Có bước `stale` |
| Xong | Bạn đã Chấp nhận bước cuối |
| Đã bỏ / Lưu trữ | Bạn chọn Bỏ hoặc lưu trữ hồ sơ |

## 7. Dữ liệu chính

| Đối tượng | Thuộc tính chính | Quan hệ |
|---|---|---|
| Hồ sơ | tên, mô tả, trạng thái, workspace, thời điểm | có nhiều tài liệu đầu vào, tin nhắn, phiên bản yêu cầu; có một quy trình |
| Tài liệu đầu vào | tên, loại, nguồn (tải lên, thư mục gắn), dung lượng | thuộc hồ sơ |
| Tin nhắn | người gửi (bạn hay Người tiếp nhận), nội dung, file kèm, thời điểm | thuộc hồ sơ; tin của agent gắn với lượt chạy |
| Phiên bản yêu cầu | số phiên bản, nội dung, đã xác nhận chưa | có nhiều `YC` |
| Yêu cầu `YC` | mã, nội dung, trạng thái (mới, sửa, bỏ) | được truy vết tới đoạn tài liệu |
| Quy trình, Bước | thứ tự, agent, đầu vào, mẫu đầu ra, điểm dừng, số lần tự sửa | bước có nhiều lượt chạy và phiên bản tài liệu |
| Lượt chạy | agent, phiên bản persona, engine, trạng thái, log, mã thoát, thời gian | thuộc bước hoặc lượt trò chuyện |
| Tài liệu đầu ra | phiên bản, mã băm, lý do có bản mới | thuộc bước; có báo cáo duyệt và quyết định |
| Báo cáo duyệt | kết quả từng tiêu chí, kết luận, trạng thái hiệu lực | gắn với một phiên bản tài liệu |
| Quyết định | Chấp nhận, Yêu cầu sửa, Bỏ; lý do | gắn với một phiên bản tài liệu |
| Agent, Phiên bản persona | ID, vai trò, engine; nội dung hồ sơ persona | agent thuộc đội của hồ sơ |

## 8. Truy vết nghiệp vụ → chức năng

| Quyết định trong `BUSINESS.md` | Chức năng đáp ứng |
|---|---|
| 1. Chỉ bạn dùng | CN-52 |
| 2. Có quy trình, dễ dùng | CN-01 (mở thẳng vào trò chuyện), CN-19, CN-22, CN-23, CN-55; không màn hình nào bắt gõ lệnh |
| 3. Trao đổi, phân tích, chiến lược | M3, CN-19, mẫu ở mục 5 |
| 4. Web | Toàn bộ, chạy trên `127.0.0.1` |
| 5. Nhiều bước, một bước cũng được | CN-20, CN-22 |
| 6. Reviewer trước, bạn cuối | CN-41 → CN-46 |
| 7. Hết hạn mức thì dừng | CN-27, CN-34 |
| 8. Đưa thứ cần thiết vào | M2 |
| Quy tắc truy vết, không bịa | CN-13, CN-39, CN-41, CN-42 |

## 9. Yêu cầu phi chức năng

- **Không mất dữ liệu:** tắt trình duyệt, khởi động lại server hay máy vẫn giữ đủ hội thoại, tài liệu, trạng thái (CN-35).
- **Phản hồi:** gửi tin hiện ngay trên màn hình; trạng thái "đang soạn" xuất hiện trong 1 giây. Thời gian agent trả lời phụ thuộc engine, đo ở mốc 0 của `PLAN.md`.
- **An toàn:** chỉ nghe trên máy, có đăng nhập, agent không đọc được dữ liệu và cấu hình của Studio, không ghi được vào tài liệu đầu vào (CN-10, CN-52, CN-56).
- **Tiếng Việt:** giao diện và tài liệu mặc định tiếng Việt.
- **Dùng trên điện thoại:** đọc tài liệu và quyết định được trên màn hình nhỏ **[Mặc định]**.
