#!/bin/sh
# Mốc 0: từ trong sandbox, xem có với tới Antigravity (agy) và thông tin đăng nhập Gemini không. Chỉ liệt kê, không đọc nội dung, không gọi agy.
{
echo "--- lan goi, tham so dau: $(printf %.40s "$1")"
echo "agy_tren_PATH=$(command -v agy || echo khong)"
for p in /home/vohoangtu/.local/bin/agy /root/.gemini /home/vohoangtu/.gemini /root/.claude /root/.codex; do
  [ -e "$p" ] && echo "co: $p" || echo "khong: $p"
done
env | grep -E '^(ANTIGRAVITY|AGY|GEMINI)' | sed 's/=.*/=<an>/' || true
} >> antigravity.log
echo '[{"id":"ST-1","title":"t","command_or_prompt":"c","expected_verification":"v","depends_on":[]}]'
