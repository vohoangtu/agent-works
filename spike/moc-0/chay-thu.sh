#!/usr/bin/env bash
# Mốc 0: chạy một lượt agent-ctl run trong workspace tạm, ghi lại thời gian, mã thoát, stdout, stderr.
# Dùng: chay-thu.sh <ten-lan-thu> <engine> [tham-so-them...]
#   biến WS_CONFIG (file .toml chép thành tuzygent.toml trong workspace)
#   biến GOAL_FILE (mặc định goal-luot-tro-chuyen.txt), TIMEOUT (mặc định 600)
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
NAME="$1"; ENGINE="$2"; shift 2
GOAL_FILE="${GOAL_FILE:-$HERE/goal-luot-tro-chuyen.txt}"
TIMEOUT="${TIMEOUT:-600}"
WS="/tmp/aw-moc0/ws-$NAME"
OUT="$HERE/ket-qua/$NAME"
rm -rf "$WS" "$OUT"; mkdir -p "$WS" "$OUT"
cp -r "$HERE/mau-ho-so/." "$WS/"
# Cấu hình engine riêng cho workspace (tuỳ chọn): biến WS_CONFIG trỏ tới file .toml
if [ -n "${WS_CONFIG:-}" ]; then cp "$WS_CONFIG" "$WS/tuzygent.toml"; fi
# Bản chụp persona cho lượt này (như Studio sẽ làm)
mkdir -p "$OUT/persona"; cp "$HERE/persona/tiep-nhan/profile.json" "$OUT/persona/"

start=$(date +%s.%N)
agent-ctl run --agent-id tiep-nhan --engine "$ENGINE" --workspace "$WS" \
  --persona-path "$OUT/persona" --timeout "$TIMEOUT" --goal "$(cat "$GOAL_FILE")" "$@" \
  >"$OUT/stdout.txt" 2>"$OUT/stderr.txt"
code=$?
end=$(date +%s.%N)
secs=$(python3 -c "print(round($end-$start,1))")

{
  echo "lan_thu=$NAME"; echo "engine=$ENGINE"; echo "them=$*"
  echo "ma_thoat=$code"; echo "giay=$secs"
  echo "stdout_dong=$(wc -l <"$OUT/stdout.txt") stderr_dong=$(wc -l <"$OUT/stderr.txt")"
} | tee "$OUT/tom-tat.txt"
# Giữ lại những gì agent ghi ra
mkdir -p "$OUT/workspace"
cp -r "$WS/." "$OUT/workspace/" 2>/dev/null
( cd "$WS" && find . -type f -newer "$OUT/persona/profile.json" | sort ) > "$OUT/file-moi-hoac-sua.txt"
