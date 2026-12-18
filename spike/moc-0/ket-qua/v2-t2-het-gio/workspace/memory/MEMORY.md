# DURABLE MEMORY & LESSONS LEARNED

Curated lessons and operational procedures discovered during autonomous runs:

- [Learned 2026-12-11T07:31:08.847799525+00:00] Exhausted retries in subtask 'Single step' of task 'Bạn là Người tiếp nhận. Đọc conversation/hoi-thoai.md, conversation/yeu-cau.md và các file trong inputs/ (chỉ đọc, không sửa inputs/).
Việc cần làm, chỉ ghi file trong conversation/:
1. Ghi câu trả lời tiếp theo của bạn cho khách vào conversation/tra-loi.md: ngắn gọn, tiếng Việt, xác nhận đã ghi những yêu cầu nào (theo mã YC-n) và hỏi tối đa 3 câu làm rõ.
2. Ghi đè conversation/yeu-cau.md bằng bản tóm tắt yêu cầu v1 với các mục: Bối cảnh, Danh sách yêu cầu (mỗi dòng bắt đầu bằng mã YC-1, YC-2...), Ràng buộc, Câu hỏi mở. Không bịa số liệu; số nào lấy từ inputs/ thì ghi rõ nguồn.
Kiểm tra: cả hai file conversation/tra-loi.md và conversation/yeu-cau.md phải tồn tại và yeu-cau.md có chứa "YC-1".' (EngineError): Timeout exceeded during computation
- [Learned 2026-12-11T07:31:18.854356657+00:00] Exhausted retries in subtask 'Single step' of task 'Bạn là Người tiếp nhận. Đọc conversation/hoi-thoai.md, conversation/yeu-cau.md và các file trong inputs/ (chỉ đọc, không sửa inputs/).
Việc cần làm, chỉ ghi file trong conversation/:
1. Ghi câu trả lời tiếp theo của bạn cho khách vào conversation/tra-loi.md: ngắn gọn, tiếng Việt, xác nhận đã ghi những yêu cầu nào (theo mã YC-n) và hỏi tối đa 3 câu làm rõ.
2. Ghi đè conversation/yeu-cau.md bằng bản tóm tắt yêu cầu v1 với các mục: Bối cảnh, Danh sách yêu cầu (mỗi dòng bắt đầu bằng mã YC-1, YC-2...), Ràng buộc, Câu hỏi mở. Không bịa số liệu; số nào lấy từ inputs/ thì ghi rõ nguồn.
Kiểm tra: cả hai file conversation/tra-loi.md và conversation/yeu-cau.md phải tồn tại và yeu-cau.md có chứa "YC-1".' (EngineError): Timeout exceeded during computation
