#!/usr/bin/env bash
# Đăng nhập Antigravity MỘT LẦN cho nhà riêng mà Studio gắn vào sandbox (xem cau-hinh/studio.toml).
# agy tự quản lý đăng nhập trong nhà riêng này, tách khỏi môi trường ngoài Studio.
#
#   bash spike/moc-0/dang-nhap-agy-sandbox.sh           # đăng nhập: mở link, dán mã vào CHÍNH terminal này
#   bash spike/moc-0/dang-nhap-agy-sandbox.sh --status  # chỉ kiểm tra: in trạng thái, mã thoát 0 = đã đăng nhập
set -euo pipefail

case "${1:-}" in
    --status) ;;
    "")
        if [[ ! -t 0 ]]; then
            echo "Mở terminal để đăng nhập. Dùng --status để kiểm tra trạng thái." >&2
            exit 2
        fi
        ;;
    *)
        echo "Cách dùng: $0 [--status]" >&2
        exit 2
        ;;
esac

AGY_BIN="${AGY_BIN:-$HOME/.local/bin/agy}"
NHA="$HOME/.tuzygent/antigravity-home"
mkdir -p "$NHA/.gemini" "$NHA/.config/antigravity"
chmod 700 "$NHA"

AGY_BIN="$(readlink -f "$AGY_BIN")"
[ -x "$AGY_BIN" ] || { echo "Không thấy agy tại $AGY_BIN" >&2; exit 2; }

# Cùng bố cục với sandbox bubblewrap của Tuzygent: HOME=/root, hệ thống chỉ đọc, không có nhà thật của máy.
args=(--unshare-pid --unshare-ipc --unshare-uts --die-with-parent
      --dev /dev --proc /proc --tmpfs /tmp)
for p in /usr /bin /sbin /lib /lib64 /etc/ssl /etc/ca-certificates /etc/pki /etc/nsswitch.conf \
         /etc/gai.conf /etc/host.conf /etc/resolv.conf /etc/hosts /etc/passwd /etc/group \
         /sys/devices/system/cpu/possible /sys/devices/system/cpu/online; do
    [ -e "$p" ] && args+=(--ro-bind "$p" "$p")
done
args+=(--dir /root
       --ro-bind "$(dirname "$AGY_BIN")" "$(dirname "$AGY_BIN")"
       --bind "$NHA/.gemini" /root/.gemini
       --bind "$NHA/.config/antigravity" /root/.config/antigravity
       --chdir /root)

if [ "${1:-}" = "--status" ]; then
    exec env -i HOME=/root PATH=/usr/local/bin:/usr/bin:/bin TERM="${TERM:-xterm}" \
        bwrap "${args[@]}" "$AGY_BIN" login --status
fi

echo "Mở đường link agy in ra, đăng nhập, rồi dán mã xác nhận vào terminal này (không dán vào chat)."
env -i HOME=/root PATH=/usr/local/bin:/usr/bin:/bin TERM="${TERM:-xterm}" LANG="${LANG:-C.UTF-8}" \
    bwrap "${args[@]}" "$AGY_BIN" login --no-browser
echo
echo "Kiểm tra lại:"
env -i HOME=/root PATH=/usr/local/bin:/usr/bin:/bin bwrap "${args[@]}" "$AGY_BIN" login --status
