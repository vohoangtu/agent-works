# Mốc 0: Báo cáo xác minh hợp đồng CLI

Ngày chạy: 2026-12-11. Bản kiểm thử: `agent-ctl 0.2.0`, commit `a800fdb`, phát hành 2026-12-10, tại `~/.cargo/bin/agent-ctl`. Engine thật: `claude` (Claude Code CLI) trong sandbox bubblewrap.

**Kết luận:** dùng được `agent-ctl run` làm lõi cho Studio, nhưng có 3 chỗ chặn phải xử lý trước Mốc 3:

1. Engine `claude` dựng sẵn **không ghi được file** mà vẫn báo thành công.
2. Một lượt hội thoại mất **3 đến 4 phút**, quá chậm để trò chuyện.
3. Agent **ghi được vào `inputs/`** và sửa được `tuzygent.toml` trong workspace.

Cả ba đều có cách xử lý, ghi ở mục "Đề xuất".

## Cách chạy lại

- `chay-thu.sh <tên> <engine> [tham số thêm]` chép `mau-ho-so/` sang `/tmp/aw-moc0/ws-<tên>`, chụp persona, chạy `agent-ctl run` không có `--auto-approve`, rồi lưu stdout, stderr, mã thoát, thời gian và file mới vào `ket-qua/<tên>/`.
- Biến `WS_CONFIG` chép một file `.toml` từ `cau-hinh/` thành `tuzygent.toml` của workspace (cấu hình engine riêng cho workspace).
- `gia-lap/` chứa các engine giả. **Mọi kết quả hết hạn mức ở đây là giả lập**, câu báo lỗi do mình đặt, không phải thông báo thật của nhà cung cấp.

## Kết quả từng lần thử

| Lần thử | Kịch bản | Mã thoát | Thời gian | Kết quả |
|---|---|---|---|---|
| f1 | Tên engine sai | 1 | 0,0 s | stderr: `Unknown engine or unsupported engine kind` |
| f2 | `--persona-path` không tồn tại | **0** | 43,9 s | Không báo lỗi, tự dùng persona dựng từ tên thư mục |
| f3 | `profile.json` hỏng | 1 | ~0 s | stderr: `Failed to parse JSON in …/profile.json` |
| t1 | Lượt hội thoại, engine `claude` dựng sẵn | **0** | 235,6 s | Báo `Completed`, 4 bước, nhưng **không ghi file nào** |
| t3a | Engine generic bọc claude, output JSON | 1 | 30,2 s | `Invalid plan JSON`: generic không bóc trường `result` |
| t3 | Engine generic bọc claude, `--permission-mode acceptEdits`, output text | 0 | **179,1 s** | Ghi đúng `conversation/tra-loi.md` và `yeu-cau.md` (có YC-1..3, câu hỏi mở, ghi nguồn số liệu); `inputs/` không đổi |
| t2 | `--timeout 20` | 1 | **639,4 s** | Cả lượt chạy lại 4 lần; stderr cuối: `Socket timeout during CLI operation` |
| q1 | Hết hạn mức ngay lúc lập kế hoạch (giả lập) | 1 | 0,0 s | stderr chỉ còn `Planner exited with code 1`, **mất câu báo hết hạn mức** |
| q2 | Hết hạn mức ở bước thực thi (giả lập) | 1 | 0,0 s | Chạy lại cả lượt 4 lần; stderr giữ nguyên câu báo lỗi |
| s2 | SIGTERM cả nhóm tiến trình `agent-ctl` khi đang chạy | 143 | | Mọi tiến trình con (bwrap, claude) thoát trong 3 s |
| s3 | SIGKILL riêng `agent-ctl` | 137 | | Mọi tiến trình con vẫn thoát trong 3 s (`--die-with-parent`) |
| w1 | Engine giả thử quyền ghi | 0 | | Cả bước lập kế hoạch lẫn bước thực thi đều chạy trong bwrap (HOME=/root); **ghi được `inputs/` và sửa được `tuzygent.toml`** |

Log nằm trong `ket-qua/`; các lần không qua `chay-thu.sh` nằm trong `ket-qua/khac/`.

## Những gì đã rõ về hợp đồng CLI

### Persona

- `--agent-id` và `--persona-path` hoạt động; hồ sơ `profile.json` được nạp đúng.
- Đường dẫn không tồn tại **không báo lỗi** (f2): CLI lặng lẽ dựng persona dự phòng. `profile.json` hỏng thì báo lỗi rõ (f3).

### stdout, stderr, mã thoát

- stdout là log dạng chữ cho người đọc: `🔹 [Executing Step]`, `🏁 Mission Finished with Status: …`, `⏱️ Duration: …`, báo cáo kiểm tra. Không có JSON để máy đọc.
- stderr chỉ có một dòng `Error: …` khi thất bại. stderr của engine bị bỏ khi engine thoát 0.
- Mã thoát chỉ có 0 và 1. Không có mã riêng cho hết hạn mức, hết giờ hay bị chặn.
- **Mã 0 không có nghĩa là có kết quả.** Bước nào không có lệnh kiểm tra máy chạy được đều thành `NeedsReview`, in ra `❌ FAIL Manual review required` nhưng vẫn tính `Completed` và thoát 0 (t1, t3).

### Duyệt mặc định (không `--auto-approve`)

- Không có lời nhắc tương tác nào, lượt chạy không bị treo chờ người.
- Kiểm tra tùy chỉnh không tự chạy, chỉ đánh dấu "cần người xem". Điều này hợp với việc Studio tự nghiệm thu.
- Lệnh bị luật an toàn chặn (ví dụ xóa file bằng `find`) cho trạng thái `WaitingApproval` (t2 lần 1).

### `--timeout`

- Tính **cho từng lần gọi engine**, không cho cả lượt.
- Một lượt gồm 1 lần lập kế hoạch, 2 đến 5 bước, mỗi bước có thể kèm vài lần "Remediation".
- Thêm cơ chế chạy lại cả lượt tối đa 3 lần nữa (`ResilientCliRunner`, áp cho lỗi hết giờ, mã thoát 1 hoặc 2, và cả lỗi có chữ "lock", nên `RED_LINE_BLOCKED` cũng bị chạy lại).
- Vì vậy `--timeout 20` kéo dài tới 639 s (t2). Câu lỗi cuối bị thay bằng câu chung chung, mất nguyên nhân thật.
- Mỗi lần chạy lại dùng lại cùng workspace, nên file đã ghi ở lần trước vẫn còn và có thể bị ghi lại.

### Dừng tiến trình

- Bwrap ngoài có nhóm tiến trình riêng, bwrap trong có session riêng, nên diệt nhóm của `agent-ctl` không chạm trực tiếp tới chúng.
- Dù vậy, cả SIGTERM nhóm lẫn SIGKILL riêng `agent-ctl` đều làm mọi tiến trình con thoát trong 3 s (nhờ `--die-with-parent`).
- Studio vẫn phải tự kiểm tra danh sách tiến trình con trước khi báo "đã dừng", đúng như PLAN mục 2.

### Lượt hội thoại

- Với quyền ghi (t3), Người tiếp nhận đọc hội thoại và inputs, ghi đúng hai file vào `conversation/`, không sửa `inputs/`, không bịa số, ghi rõ số liệu giả là giả.
- Mỗi bước là một lần gọi `claude -p` mới, **không chia sẻ ngữ cảnh** giữa các bước (bước 4 của t3 không tìm được kết quả bước 1).
- Mỗi lượt mất 3 đến 4 phút vì planner luôn tách 2 đến 5 bước, mỗi bước khoảng 40 đến 60 s.

### Hết hạn mức

- Nhận diện chỉ **dựa vào chữ**: trong runtime có danh sách cụm như `rate limit`, `quota exceeded`, `insufficient_quota`, `credit balance`… Khớp thì dừng sửa lỗi và đánh dấu `Failed` với câu `Exit code non-zero: N | stdout: …`.
- Hết hạn mức ở bước thực thi: câu báo lỗi còn trong stderr (q2), nhưng cả lượt vẫn bị chạy lại 3 lần nữa.
- Hết hạn mức lúc lập kế hoạch: câu báo lỗi bị mất (q1), Studio không phân biệt được với lỗi thường.
- **Chưa thử với lỗi hết hạn mức thật** của nhà cung cấp; câu chữ thật cần đối chiếu khi gặp.

### Tác dụng phụ trong workspace

- Mỗi lượt tạo `memory/scratchpad.md` và `storage/persona_memory/` (SQLite, `COMPETENCE.md`, `LEARNING_STRATEGIES.md`).
- t1 không ghi được gì mà `COMPETENCE.md` vẫn ghi "Passed 4 automated verifications": bộ nhớ persona **học nhầm thành công**.

## Ảnh hưởng tới PLAN

- **Studio phải tự kiểm tra kết quả**, không tin mã thoát: file đầu ra có tồn tại, có thay đổi, có đủ mục. Đây đúng là tầng kiểm tra tự động ở Mốc 5, nhưng cần dùng ngay từ Mốc 3.
- **Studio tự kiểm tra persona** có `profile.json` đọc được và ID khớp trước khi gọi CLI.
- **Studio tự giữ giới hạn thời gian cho cả lượt** và diệt nhóm tiến trình khi quá giờ; `--timeout` chỉ là giới hạn từng lần gọi engine.
- **`quota_exhausted` hiện chỉ nhận ra được bằng cách dò chữ** trong stdout và stderr, và không bắt được khi lỗi xảy ra lúc lập kế hoạch. Cần sửa CLI (xem dưới).
- **"Agent không ghi được vào `inputs/`" chưa đạt**: sandbox gắn cả workspace ở chế độ ghi. `tuzygent.toml` trong workspace cũng bị agent sửa được, mà file này quyết định engine của lượt sau.
- Bộ nhớ persona của Tuzygent trong workspace đang học sai; Studio không nên dựa vào nó.

## Đề xuất

Sửa nhỏ trong `tuzygent/` (được phép theo PLAN; chờ bạn đồng ý trước khi làm):

1. **Engine claude có quyền ghi:** thêm tùy chọn cấu hình `permission_mode` (hoặc dùng `args` trong `engines.toml`, hiện bị bỏ qua) cho engine `claude_code`. Trước mắt có thể dùng engine `generic` như `cau-hinh/claude-ghi.toml`.
2. **Chế độ một lần gọi cho hội thoại:** `run --single-step` (hoặc lệnh `ask`) gọi engine đúng một lần với persona và sandbox, bỏ planner. Một lượt hội thoại sẽ còn khoảng 40 đến 60 s thay vì 3 đến 4 phút.
3. **Tắt chạy lại cả lượt:** cờ `--max-retries 0`, để Studio tự quyết định chạy lại, và giữ nguyên câu lỗi gốc.
4. **Mã thoát riêng:** ví dụ 75 cho hết hạn mức (kể cả lúc lập kế hoạch), 124 cho hết giờ; in thêm một dòng tóm tắt JSON cuối stdout.
5. **Persona không tồn tại thì báo lỗi** thay vì dựng persona dự phòng.
6. **Không ghi `COMPETENCE.md`** khi kiểm tra chỉ ở mức "cần người xem".
7. **Gắn `inputs/` chỉ đọc** trong bwrap (thêm `--ro-bind` cho thư mục con), và chỉ đọc cấu hình engine từ ngoài workspace (hoặc Studio ghi lại `tuzygent.toml` trước mỗi lượt).

Nếu chưa muốn sửa `tuzygent/`, Studio vẫn chạy được với: engine generic như t3, giới hạn giờ riêng, kiểm tra file đầu ra, dò chữ để nhận hết hạn mức, và chụp mã băm `inputs/` trước và sau mỗi lượt để phát hiện bị sửa. Nhược điểm: hội thoại vẫn 3 đến 4 phút mỗi lượt.

## Chưa kiểm tra

- Engine `antigravity` (mặc định trong `engines.toml`) và `codex`: chưa chạy lượt hội thoại nào.
- Lỗi hết hạn mức thật của nhà cung cấp.
- So sánh có `--auto-approve`: bỏ qua vì PLAN đã chốt không dùng.

---

## Vòng 2: sau khi sửa `tuzygent/` (2026-12-11)

Bạn đồng ý cả 7 đề xuất. Đã sửa trong `tuzygent/` (chưa commit; 17 file, thêm 11 test mới). Build sạch, `cargo test` cho `agent-engine`, `agent-runtime`, `agent-cli`: **709 qua, 0 lỗi**; clippy không cảnh báo. Bản mới được cài vào `~/.cargo/bin/agent-ctl`; bản cũ giữ ở `~/.cargo/bin/agent-ctl.bak-a800fdb`.

**Kết luận:** cả 3 chỗ chặn đã gỡ. Một lượt hội thoại còn **36,7 s** (trước 179 đến 236 s), ghi đúng file và có kiểm tra máy.

### Đã sửa gì

| # | Đề xuất | Cách làm |
|---|---|---|
| 1 | Engine claude ghi được file | `permission_mode = "acceptEdits"` trong `[engines.claude]`. Khi Claude vẫn từ chối công cụ nào, đầu ra có thêm dòng `[claude_code] permission denied for N tool call(s)` thay vì im lặng. Engine `generic` nay cũng hiểu `output_parser = "json"`. |
| 2 | Một lần gọi cho hội thoại | `--single-step`: bỏ planner, chạy mục tiêu thành đúng 1 bước. `--verify SPEC` (lặp được) gắn kiểm tra máy cho bước đó. |
| 3 | Tắt chạy lại cả lượt | `--max-retries N` (mặc định 3). Hết hạn mức, lỗi xác thực, lỗi tham số **không bao giờ chạy lại**. Câu lỗi gốc được giữ. |
| 4 | Mã thoát riêng | Xem bảng dưới. Hết hạn mức lúc lập kế hoạch nay giữ nguyên câu báo và dừng ngay, không thử lập kế hoạch lần 2. Thêm `--summary-json`. |
| 5 | Persona sai thì báo lỗi | Thư mục không có hoặc không có `profile.yaml`/`profile.json`/`IDENTITY.md` thì thoát 2. ID persona khác `--agent-id` thì cảnh báo. |
| 6 | Không học nhầm | `COMPETENCE.md` chỉ ghi khi **mọi** kiểm tra là kiểm tra máy và đều qua. |
| 7 | `inputs/` chỉ đọc, cấu hình ngoài workspace | `--readonly-path inputs` gắn lại thư mục con bằng `--ro-bind` (bwrap) hoặc `:ro` (docker); đường dẫn tuyệt đối, `..`, symlink ra ngoài bị từ chối. `--engines-config FILE` đọc cấu hình từ file chỉ định và **bỏ qua** `tuzygent.toml` trong workspace. |

### Hợp đồng CLI mới cho Studio

Lệnh mẫu một lượt hội thoại:

```
agent-ctl run --agent-id tiep-nhan --engine claude --workspace <ws> \
  --persona-path <ban-chup-persona> --engines-config <ngoai-ws>/studio.toml \
  --single-step --readonly-path inputs --max-retries 0 --timeout 300 --summary-json \
  --verify "file: conversation/tra-loi.md" --verify "contains: conversation/yeu-cau.md | YC-1" \
  --goal "<lời dặn>"
```

| Mã thoát | Ý nghĩa | Trạng thái lượt chạy trong Studio |
|---|---|---|
| 0 | Hoàn tất | `succeeded` (vẫn tự nghiệm thu) |
| 1 | Thất bại thường | `failed` |
| 2 | Sai tham số, persona, cấu hình engine; chưa chạy gì | `failed` (lỗi cấu hình) |
| 3 | Bước bị luật an toàn chặn, chờ duyệt | `needs_user` |
| 69 | Hết hạn mức hoặc lỗi xác thực | `quota_exhausted` |
| 124 | Hết giờ | `failed` (hết giờ) |
| 130 | Bị hủy | `cancelled` |

Dòng cuối stdout khi có `--summary-json`:

```
TUZYGENT_RUN_SUMMARY {"attempts":1,"checks_needing_review":0,"checks_passed":2,"duration_ms":36672,"engine":"claude","error":null,"exit_code":0,"status":"completed"}
```

`status` là một trong `completed`, `failed`, `usage_error`, `needs_approval`, `auth_or_quota`, `timeout`, `canceled`.

### Kết quả chạy lại

| Lần thử | Kịch bản | Mã thoát | Thời gian | Kết quả |
|---|---|---|---|---|
| v2-t1 | Lượt hội thoại thật, engine `claude`, lệnh mẫu trên | 0 | **36,7 s** | Ghi `tra-loi.md` (xác nhận YC-1..4, 3 câu hỏi) và `yeu-cau.md`; 2/2 kiểm tra máy qua; `inputs/` không đổi |
| v2-ghi-inputs | Engine giả thử ghi `inputs/` với `--readonly-path inputs` | 0 | | `GHI_INPUTS=LOI`: bị chặn. Không có kiểm tra máy nên **không** ghi `COMPETENCE.md` |
| v2-q1 | Hết hạn mức lúc lập kế hoạch (giả lập) | **69** | 7 ms | Giữ câu `429 rate limit - quota exceeded…`, 1 lần chạy |
| v2-q2 | Hết hạn mức ở bước thực thi (giả lập) | **69** | 11 ms | Giữ câu báo, 1 lần chạy (trước: 4 lần) |
| v2-t2 | `--timeout 5 --max-retries 1`, claude thật | **124** | 20,0 s | Đúng 2 lần chạy, câu `Timeout exceeded during computation` |
| v2-f2 | `--persona-path` không tồn tại | **2** | 0 s | `Persona directory not found` (trước: thoát 0) |
| | `--engines-config` trỏ file không có | 2 | 0 s | `Cannot read engines config …` |
| | `--readonly-path ../etc` | 2 | 0 s | Từ chối |

Cấu hình dùng: `cau-hinh/studio.toml`. Log trong `ket-qua/v2-*`.

### Còn lưu ý

- **Mỗi lần chạy có thể kéo tới khoảng 2 lần `--timeout`**: bản thân engine CLI tự thử lại 1 lần khi hết giờ (v2-t2: 10 s mỗi lần với `--timeout 5`). Studio vẫn giữ đồng hồ riêng cho cả lượt.
- `--verify` chỉ nhận kiểm tra máy (`file:`, `contains:`, `json:`, `command:`…). Câu tự do vẫn thành "cần người xem" và vẫn thoát 0.
- `--auto-approve` trong CLI mặc định là bật và không tắt được bằng cờ; với `--single-step` có kiểm tra máy thì không ảnh hưởng. Chưa sửa.
- `COMPETENCE.md` lấy nguyên câu lời dặn làm tên năng lực, khá dài. Không ảnh hưởng Studio vì Studio không dựa vào bộ nhớ này.
- Chế độ `--single-step` chưa thử với bước Phân tích nghiệp vụ hay Phương án chiến lược (tài liệu dài hơn); có thể cần `--timeout` lớn hơn.

---

## Vòng 3: tách khỏi Antigravity (2026-12-11)

Người dùng báo: theo chính sách Antigravity, Claude hoặc Codex gọi sang Antigravity là vi phạm. Tin tức về bản sửa điều khoản gần đây mâu thuẫn nhau, nên Studio chọn cách an toàn: không bao giờ chạm tới Antigravity.

**Đính chính sau khi đọc điều khoản gốc** ([Terms](https://antigravity.google/terms), [FAQ](https://antigravity.google/docs/faq/), đọc ngày 2026-12-11):
- **Được phép:** chạy `agy` nguyên bản qua các cách Google hỗ trợ:
  - bọc bằng giao diện khác (Agent Client Protocol, lệnh `agy acp`);
  - gọi nó như công cụ hoặc agent con từ chương trình khác;
  - chạy `agy -p` không giao diện;
  - tùy biến bằng custom agent, MCP server, skill, rule, hook, plugin.
- **Cấm:**
  - dùng token đăng nhập Antigravity bên trong phần mềm khác;
  - sửa hoặc lách runtime;
  - dùng `agy` như proxy mô hình thô cho vòng lặp agent bên ngoài;
  - chia sẻ, gộp hoặc bán lại tài khoản cho nhiều người.
- **Hậu quả khi vi phạm:** bị khóa quyền dùng Antigravity, có đường khiếu nại; không ảnh hưởng tài khoản Google.
- **Engine `antigravity` của Tuzygent** gọi `agy -p … --output-format stream-json --mode … --dangerously-skip-permissions`, không đọc token: thuộc diện được phép. Vùng xám: bước lập kế hoạch chỉ xin `agy` trả về JSON kế hoạch cho vòng lặp của Tuzygent, gần với "proxy mô hình". Dùng `--single-step` thì `agy` tự làm trọn việc như agent con.
- Các khóa dưới đây vẫn giữ: Studio bản đầu dùng `claude`, và việc gắn `~/.gemini` vào sandbox của engine khác là để lộ thông tin đăng nhập không cần thiết.

- **Các lần chạy Mốc 0 trước đó không gọi Antigravity:** chỉ dùng `claude`, `claude-ghi` (bọc claude) và engine giả.
- **Rủi ro tìm thấy:**
  - `~/.tuzygent/engines.toml` để mặc định `antigravity`, nên lệnh thiếu `--engine` sẽ gọi Antigravity.
  - Sandbox của **mọi** engine, kể cả claude, được gắn `~/.gemini` (đăng nhập Gemini/Antigravity) vào `/root/.gemini`.
  - `agy` không với tới được từ trong sandbox.
- **Đã khóa trong `cau-hinh/studio.toml`:** mặc định `claude`, chỉ gắn đăng nhập Claude và Codex, bỏ biến môi trường Gemini/Antigravity, trỏ engine `antigravity` tới file không tồn tại.
- **Kiểm tra lại** (engine giả `gia-lap/thu-antigravity.sh`, chỉ liệt kê đường dẫn, không đọc nội dung):

| Lần thử | Kết quả |
|---|---|
| v3-truoc | `/root/.gemini` **có** trong sandbox |
| v3-sau | `/root/.gemini` không còn; `/root/.claude`, `/root/.codex` vẫn có |
| Bỏ `--engine` | Dùng `claude` |
| `--engine antigravity` | Thoát 1 ngay, không chạy gì |

- Chưa đổi `~/.tuzygent/engines.toml` (cấu hình chung của máy, mặc định vẫn là `antigravity`); chờ người dùng quyết định.

## Vòng 4: sửa Tuzygent theo điều khoản Antigravity

Sửa trong mã Tuzygent (chưa commit), để đúng điều khoản kể cả khi không có `studio.toml`:

- **Đăng nhập theo từng engine.** Mỗi mục `mount_credentials` chỉ vào sandbox của engine sở hữu nó (khóa mới `engines = [...]`; bỏ trống thì suy theo đường dẫn). `~/.gemini` và biến `ANTIGRAVITY_*`, `AGY_*`, `GEMINI_*` chỉ vào sandbox `antigravity`. Lệnh kiểm tra (verification) không nhận đăng nhập nào.
- **Antigravity chỉ nhận nguyên việc.** Planner không xin `agy` JSON kế hoạch mà giao cả mục tiêu thành một bước. Remediation không xin JSON cách sửa mà giao lại đúng bước hỏng kèm lỗi. Critic và refiner từ chối engine này.
- Cấu hình mẫu (`tuzygent.toml`, `scripts/bootstrap.sh`, README, INTEGRATION) ghi rõ `engines` cho từng mount; README có mục điều khoản Antigravity; CHANGELOG có mục "Changed".
- Kiểm tra: build cả workspace sạch, clippy sạch; 717 test engine/runtime/cli và 313 test server/core/domain đều qua (thêm 8 test mới).

**Chạy thử** với mount mặc định của `~/.tuzygent/engines.toml` (vẫn gắn `~/.gemini` cho mọi engine), cấu hình `cau-hinh/thu-pham-vi-dang-nhap.toml`. Cả ba engine đều chạy script dò, không chạy `agy` hay `claude` thật:

| Lần thử | Số lần gọi engine | Thấy trong sandbox |
|---|---|---|
| v4-thu-generic (generic) | 2 (lập kế hoạch + 1 bước) | Không có đăng nhập nào |
| v4-thu-claude (kiểu claude) | 2 (lập kế hoạch + 1 bước) | Chỉ `/root/.claude` |
| v4-thu-agy (kiểu antigravity) | **1** (không lập kế hoạch) | Chỉ `/root/.gemini` |

- Biến môi trường `ANTIGRAVITY_*`/`GEMINI_*` không đặt trên máy này, nên phần lọc biến chỉ được kiểm bằng test đơn vị.
- Chưa chạy `agy` thật. Nơi `agy` cất đăng nhập (`~/.gemini/antigravity-cli`, có thể cả `~/.config/antigravity`) chưa xác minh; nếu `agy` cần thêm `~/.config/antigravity` thì thêm mount với `engines = ["antigravity"]`.
- Driver `host` không có sandbox nên không tách đăng nhập được.
- Binary mới đã cài vào `~/.cargo/bin/agent-ctl`; bản trước lưu ở `~/.cargo/bin/agent-ctl.bak-vong2`.

## Vòng 5 — Mở Antigravity cho Studio

- [Cấu hình Studio](cau-hinh/studio.toml) cho phép chọn `antigravity`, dùng Claude mặc định và chạy trong Bubblewrap. Antigravity nhận nguyên việc qua `agy -p`. Thư mục trạng thái riêng cho Antigravity có quyền ghi trong sandbox của chính nó.
- `agent-ctl engines --engines-config …` và `agent-ctl run --engines-config …` cùng đọc cấu hình Studio. Cấu hình trong hồ sơ bị bỏ qua.
- Chạy thử với engine giả qua cùng cấu hình Studio. Lượt thành công gọi engine một lần, ghi đúng tệp đầu ra, đạt kiểm tra nội dung và giữ nguyên `inputs/`. Trạng thái Antigravity ghi được trong hai thư mục riêng. Engine thử không thấy thư mục đăng nhập của Claude/Codex. Khi CLI giả báo lỗi đăng nhập có chữ `timed out`, Tuzygent trả `auth_or_quota` (mã 69) sau một lần gọi.
- Kiểm tra `agy` thật trong Bubblewrap. `login --status` báo chưa đăng nhập. Lượt giao việc trực tiếp chờ đăng nhập tới khi hết giờ. Kiểm tra trạng thái trước khi giao việc để Studio có thể báo ngay khi cần đăng nhập. Chưa xác minh lượt tạo tệp bằng `agy` thật.

### Đăng nhập Antigravity cho Studio

Chạy từ thư mục AgentWorkspace.

```bash
bash spike/moc-0/dang-nhap-agy-sandbox.sh
bash spike/moc-0/dang-nhap-agy-sandbox.sh --status
```

Mở đường dẫn do `agy` in ra và nhập mã xác nhận ở terminal đang chạy lệnh. Dùng `--status` để xác nhận đăng nhập trước khi chạy thử một lượt Studio.
