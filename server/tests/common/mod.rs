#![allow(dead_code)] // each test binary uses its own part of the fixture

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

use agent_workspace::{Config, RunStatus, Studio, router};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

pub struct Fixture {
    pub dir: TempDir,
    pub data: PathBuf,
    pub attachments: PathBuf,
    pub cli: PathBuf,
    pub engines: PathBuf,
    pub login: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let attachments = dir.path().join("attachments");
        let data = dir.path().join("data");
        let cli = dir.path().join("agent-ctl");
        let engines = dir.path().join("studio.toml");
        let login = dir.path().join("agy-status");
        fs::create_dir(&attachments).unwrap();
        fs::write(&engines, "").unwrap();
        executable(&login, "#!/bin/sh\nexit 1\n");
        executable(
            &cli,
            r###"#!/bin/sh
set -eu
if [ "$1" = engines ]; then
  printf '%s\n' '🛡️  Configured Sandbox:   bubblewrap' '  • [claude] (kind: claude_code)' '  • [antigravity] (kind: antigravity)' '  • [internal] (kind: generic)'
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --workspace) checked="$2"; shift ;;
      --test) tested="$2"; shift ;;
    esac
    shift
  done
  if [ -n "${tested:-}" ]; then
    if [ -n "$(ls -A "$checked")" ] || [ "$(pwd)" != "$checked" ]; then
      echo "Error: the check folder is not empty" >&2; exit 1
    fi
    echo '  ✅ Success in 12ms (exit code: 0)'
  fi
  exit
fi
test "$1" = run
shift
while [ "$#" -gt 0 ]; do
  case "$1" in
    --goal) goal="$2"; shift ;;
    --agent-id) agent="$2"; shift ;;
    --persona-path) persona="$2"; shift ;;
    --verify) file="${2#file: }"; shift ;;
    --single-step) step=1 ;;
    --readonly-path) readonly="${readonly:-}$2,"; shift ;;
    --sandbox) sandbox="$2"; shift ;;
    --engine) engine="$2"; shift ;;
    --engines-config) config="$2"; shift ;;
    --model) model="$2"; shift ;;
  esac
  shift
done
test -f "$config"
if [ -n "${model:-}" ]; then printf '%s\n' "$model" >>"$(dirname "$config")/models.log"; fi
test "$readonly:$sandbox:$step" = "inputs,conversation,:bubblewrap:1"
grep -q "\"id\": \"$agent\"" "$persona/profile.json"
case "$goal" in
  "Bạn là Người tiếp nhận"*)
    printf '%s\n' "$goal" | grep -Fq 'hỏi tối đa một câu'
    printf '%s\n' "$goal" | grep -Fq 'Ghi chi tiết có thể chốt sau vào Câu hỏi mở'
    out=$(dirname "$file")
    history="conversation/$(basename "$out")/hoi-thoai.md"
    last=$(awk '/^## Khách hàng/ { text="" } { text = text "\n" $0 } END { print text }' "$history")
    case "$last" in
      *đợi*) sleep 30 ;;
    esac
    summary="## Bối cảnh
Quán cà phê.
## Mục tiêu
Tăng khách.
## Danh sách yêu cầu
- YC-1: Đặt bàn trước
## Ràng buộc
Không có
## Ngoài phạm vi
Không có
## Câu hỏi mở
- Ngân sách bao nhiêu?"
    # The first try of a "sai mẫu" message forgets every section.
    case "$last" in
      *"sai mẫu"*) if [ ! -e retried ]; then : >retried; summary="thiếu mục"; fi ;;
    esac
    printf 'Đã ghi nhận.\n' >"$out/tra-loi.md"
    printf '%s\n' "$summary" >"$out/yeu-cau.md"
    exit 0 ;;
esac
case "$goal" in
  "Soạn tài liệu «"*)
    out=$(dirname "$file")
    sources="conversation/$(basename "$out")"
    requirement="$sources/yeu-cau-da-xac-nhan.md"
    name=$(basename "$file")
    codes=$(grep -o 'YC-[0-9]*' "$requirement" | tr '\n' ' ')
    printf '%s\n' "$goal" | grep -Fq 'Trả lời đủ mọi yêu cầu đã xác nhận: YC-1'
    printf 'đang soạn %s\n' "$name"
    case "$name" in
      phan-tich.md|phan-tich-[0-9]*.md)
        set -- 'Bối cảnh và mục tiêu' 'Tác nhân' 'Quy trình hiện tại' 'Quy trình mong muốn' \
          'Quy tắc nghiệp vụ' 'Dữ liệu chính' 'Ca sử dụng' 'Truy vết YC' 'Câu hỏi mở' ;;
      phuong-an.md|phuong-an-[0-9]*.md)
        ls "$sources" | grep -q '^phan-tich'
        # A strategy that reads only the second analysis never sees the first one.
        if grep -q 'chỉ-rủi-ro' "$requirement"; then test ! -e "$sources/phan-tich.md"; fi
        if grep -q 'làm-chậm' "$requirement"; then sleep 30; fi
        if grep -q 'hết-lượt' "$requirement" && [ ! -e quota-hit ]; then
          : >quota-hit
          printf '%s\n' 'TUZYGENT_RUN_SUMMARY {"status":"auth_or_quota","exit_code":69,"error":"HTTP 429: quota exhausted"}'
          exit 69
        fi
        set -- 'Tóm tắt vấn đề' 'Các phương án' 'Bảng so sánh' 'Đề xuất và lý do' \
          'Bước tiếp theo' 'Truy vết YC' 'Câu hỏi mở'
        # The first try of a "quên-mục" requirement drops the recommendation.
        if grep -q 'quên-mục' "$requirement" && [ ! -e forgot ]; then
          : >forgot
          set -- 'Tóm tắt vấn đề' 'Các phương án'
        fi ;;
      thi-truong.md|thi-truong-[0-9]*.md)
        set -- 'Bối cảnh và mục tiêu' 'Khách hàng mục tiêu' 'Đối thủ và điểm khác biệt' \
          'Kênh tiếp cận' 'Thông điệp chính' 'Truy vết YC' 'Câu hỏi mở' ;;
      chien-dich.md|chien-dich-[0-9]*.md)
        ls "$sources" | grep -q '^thi-truong'
        set -- 'Mục tiêu và chỉ số' 'Các phương án' 'Bảng so sánh' 'Đề xuất và lý do' \
          'Lịch triển khai' 'Ngân sách và nguồn lực' 'Đo lường và điều chỉnh' 'Truy vết YC' 'Câu hỏi mở' ;;
      kenh-noi-dung.md|kenh-noi-dung-[0-9]*.md)
        ls "$sources" | grep -q '^thi-truong'
        set -- 'Mục tiêu và chỉ số' 'Kênh và định dạng' 'Trụ cột nội dung' 'Lịch đăng' \
          'Trả lời bình luận và tin nhắn' 'Đo lường và điều chỉnh' 'Truy vết YC' 'Câu hỏi mở' ;;
      backlog.md|backlog-[0-9]*.md)
        ls "$sources" | grep -q '^phan-tich'
        set -- 'Mục tiêu sản phẩm và người dùng' 'Phạm vi bản đầu' 'Backlog' \
          'User story và tiêu chí chấp nhận' 'Thứ tự phát hành' 'Truy vết YC' 'Câu hỏi mở' ;;
      kien-truc.md|kien-truc-[0-9]*.md)
        ls "$sources" | grep -q '^backlog'
        set -- 'Bối cảnh và ràng buộc' 'Hiện trạng hệ thống' 'Các phương án' 'Đề xuất và lý do' \
          'Kiến trúc đề xuất' 'Dữ liệu và tích hợp' 'Yêu cầu phi chức năng' 'Truy vết YC' 'Câu hỏi mở' ;;
      thiet-ke-ky-thuat.md|thiet-ke-ky-thuat-[0-9]*.md)
        ls "$sources" | grep -q '^kien-truc'
        set -- 'Hiện trạng mã' 'Thành phần và trách nhiệm' 'Giao diện và mô hình dữ liệu' \
          'Chia việc' 'Chiến lược kiểm thử' 'Triển khai và quay lui' 'Truy vết YC' 'Câu hỏi mở' ;;
      ke-hoach-du-an.md|ke-hoach-du-an-[0-9]*.md)
        ls "$sources" | grep -q '^thiet-ke-ky-thuat'
        set -- 'Phạm vi và mục tiêu' 'Mốc và lịch' 'Nguồn lực và vai trò' 'Phụ thuộc' \
          'Rủi ro và cách xử lý' 'Cách theo dõi' 'Truy vết YC' 'Câu hỏi mở' ;;
    esac
    for section do
      printf '## %s\nDựa trên %s\n' "$section" "$codes"
      if [ "$section" = 'Các phương án' ]; then printf '### A\nGọn.\n### B\nĐầy đủ.\n'; fi
    done >"$file"
    # A revision must come with the old version and what to change.
    if printf '%s\n' "$goal" | grep -q 'Đây là lần sửa'; then
      test -f "$sources/${name%.md}-ban-truoc.md"
      cat "$sources/nhan-xet.md" >>"$file"
    fi
    exit 0 ;;
esac
case "$goal" in
  "Chủ dự án đã chấp nhận"*)
    out=$(dirname "$file")
    sources="conversation/$(basename "$out")"
    ls "$sources" | grep -q '^nhan-xet-'
    printf '%s\n' '```json' '{"lessons":[{"text":"Luôn nêu  phương án\ntối thiểu trước.","reason":"Reviewer chưa đạt"},{"text":"luôn nêu phương án tối thiểu trước.","reason":"trùng"},{"text":"","reason":"rỗng"},{"text":"Ghi nguồn cho từng số liệu.","reason":"Bạn yêu cầu sửa"}]}' '```' >"$file"
    exit 0 ;;
esac
case "$goal" in
  "Chấm tài liệu tư vấn"*)
    out=$(dirname "$file")
    requirement="conversation/$(basename "$out")/yeu-cau-da-xac-nhan.md"
    if grep -q 'chấm-hỏng' "$requirement" && [ ! -e bad-report ]; then
      : >bad-report
      printf 'đạt hết\n' >"$file"
      exit 0
    fi
    ok='{"passed":true,"reason":"Ổn."}'
    entries=
    judged=$(printf '%s\n' "$goal" | grep '^Chỉ chấm' | grep -o '[a-z][a-z0-9-]* (' | tr -d ' (')
    for target in $judged; do
      kind=${target%%-*}
      first=$ok
      if [ "$kind" = analysis ] && grep -q 'chê-phân-tích' "$requirement"; then
        first='{"passed":false,"reason":"Thiếu ca sử dụng."}'
      fi
      if [ "$kind" = strategy ] && grep -q 'khó-tính' "$requirement"; then
        first='{"passed":false,"reason":"Thiếu phương án rẻ."}'
      fi
      criteria="\"du_yeu_cau\":$first,\"nhat_quan\":$ok,\"khong_bia\":$ok,\"cau_hoi_mo\":$ok"
      case "$kind" in strategy|campaign|architecture) criteria="$criteria,\"so_sanh\":$ok" ;; esac
      case "$kind" in architecture|design) criteria="$criteria,\"khop_ma\":$ok" ;; esac
      entries="$entries${entries:+,}{\"step\":\"$target\",\"criteria\":{$criteria}}"
    done
    printf '{"reviews":[%s]}\n' "$entries" >"$file"
    exit 0 ;;
  slow*) sleep 30 ;;
  quota*)
    printf '%s\n' 'TUZYGENT_RUN_SUMMARY {"status":"auth_or_quota","exit_code":69,"error":"HTTP 429: quota exhausted"}'
    exit 69 ;;
  ambiguous*) exit 69 ;;
  login*)
    printf '%s\n' 'TUZYGENT_RUN_SUMMARY {"status":"auth_or_quota","exit_code":69,"error":"401 unauthorized"}'
    exit 69 ;;
  linger*)
    setsid sh -c 'echo "con đã chạy"; while :; do printf . >> heartbeat; sleep 0.05; done' &
    wait ;;
  logs*)
    printf 'đầu\n'; printf 'configured-'; printf 'fixture-secret\n'
    printf 'Authorization: Bearer opaque-fixture-credential\n' >&2
    printf '%s\n' '-----BEGIN PRIVATE KEY-----' 'fixture-private-key-line' '-----END PRIVATE KEY-----' >&2
    printf 'cuối\n'
    printf 'kết quả\n' >"$file" ;;
  noisy*)
    yes 'dòng dài lặp lại' | head -n 5100
    printf 'kết quả\n' >"$file" ;;
  missing*) exit 0 ;;
  symlink*) ln -s /etc/passwd "$file"; exit 0 ;;
  *) printf '%s\n' "$engine" >"$file" ;;
esac
"###,
        );
        Self {
            dir,
            data,
            attachments,
            cli,
            engines,
            login,
        }
    }

    pub fn open(&self, timeout: u64) -> Studio {
        Studio::open(Config {
            review_fixes: 2,
            data_dir: self.data.clone(),
            attachment_root: self.attachments.clone(),
            agent_ctl: self.cli.clone(),
            engines_config: self.engines.clone(),
            antigravity_status: self.login.clone(),
            timeout: Duration::from_secs(timeout),
            port: 8710,
        })
        .unwrap()
    }

    pub fn key(&self) -> String {
        fs::read_to_string(self.data.join("access-token"))
            .unwrap()
            .trim()
            .to_owned()
    }

    pub async fn call(
        &self,
        studio: &Studio,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        send(
            router(studio.clone()),
            method,
            path,
            Some(&self.key()),
            None,
            body.map(|body| ("application/json", body.to_string())),
        )
        .await
    }

    pub async fn create_case(&self, studio: &Studio) -> (Uuid, Value) {
        let (code, case) = self
            .call(
                studio,
                Method::POST,
                "/api/cases",
                Some(json!({"name": "Kế hoạch mở cửa hàng", "description": "Thử nghiệm"})),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{case}");
        let case = id(&case);
        let (code, agents) = self
            .call(
                studio,
                Method::GET,
                &format!("/api/cases/{case}/agents"),
                None,
            )
            .await;
        assert_eq!(code, StatusCode::OK);
        (case, agents)
    }

    pub fn workspace(&self, case: Uuid) -> PathBuf {
        self.data.join("workspaces").join(case.to_string())
    }
}

pub fn executable(path: &Path, contents: &str) {
    fs::write(path, contents).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

pub fn id(entity: &Value) -> Uuid {
    entity["id"].as_str().unwrap().parse().unwrap()
}

pub async fn send(
    router: Router,
    method: Method,
    path: &str,
    key: Option<&str>,
    origin: Option<&str>,
    body: Option<(&str, String)>,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "127.0.0.1:8710");
    if let Some(key) = key {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    if let Some(origin) = origin {
        request = request.header("origin", origin);
    }
    let request = match body {
        Some((mime, body)) => request.header("content-type", mime).body(Body::from(body)),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let code = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let data = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (code, data)
}

pub async fn upload(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    names: &[&str],
) -> (StatusCode, Value) {
    let files = names.iter().map(|name| format!(
        "--aw-boundary\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{name}\"\r\nContent-Type: text/plain\r\n\r\nTài liệu thử\r\n",
    )).collect::<String>() + "--aw-boundary--\r\n";
    send(
        router(studio.clone()),
        Method::POST,
        &format!("/api/cases/{case}/inputs"),
        Some(&fixture.key()),
        None,
        Some(("multipart/form-data; boundary=aw-boundary", files)),
    )
    .await
}

pub async fn wait_run(fixture: &Fixture, studio: &Studio, case: Uuid, run: Uuid) -> RunStatus {
    let path = format!("/api/cases/{case}/runs/{run}");
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let (code, state) = fixture.call(studio, Method::GET, &path, None).await;
            assert_eq!(code, StatusCode::OK, "{state}");
            let status: RunStatus = serde_json::from_value(state["status"].clone()).unwrap();
            if status.is_finished() {
                if status == RunStatus::Failed {
                    let db =
                        rusqlite::Connection::open(fixture.data.join("studio.sqlite3")).unwrap();
                    let logs: Option<String> = db
                        .query_row(
                            "SELECT group_concat(text) FROM run_logs WHERE run_id = ?1",
                            [run],
                            |row| row.get(0),
                        )
                        .unwrap();
                    eprintln!("Lượt thử: {state}; log đã che: {logs:?}");
                }
                return status;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("lượt chạy kết thúc")
}
