#!/bin/sh
# GIẢ LẬP: lập kế hoạch thì trả một kế hoạch 1 bước hợp lệ; bước thực thi thì báo hết hạn mức và thoát 1.
# Câu báo lỗi là câu tự đặt, không phải thông báo thật của nhà cung cấp.
case "$1" in
  *"System Architect and Planner"*)
    echo '[{"id":"ST-1","title":"Ghi tra loi","command_or_prompt":"Ghi conversation/tra-loi.md","expected_verification":"file ton tai","depends_on":[]}]'
    exit 0;;
esac
echo "Error: 429 rate limit - quota exceeded for this account (gia lap Moc 0)" >&2
echo "Error: 429 rate limit - quota exceeded for this account (gia lap Moc 0)"
exit 1
