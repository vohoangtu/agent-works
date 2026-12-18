use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    time::Duration,
};

mod common;

use common::*;

use agent_workspace::{Config, Error, RunRequest, RunStatus, Studio, router};
use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

fn task(case_id: Uuid, agent_id: Uuid, goal: &str) -> RunRequest {
    RunRequest {
        case_id,
        agent_id,
        goal: goal.into(),
        output_files: vec!["result.md".into()],
        answers: None,
        task: None,
        learn: false,
    }
}

#[tokio::test]
async fn cases_and_personas_survive_restart_and_edits_are_versioned() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, agents) = fixture.create_case(&studio).await;
    let (other, other_agents) = fixture.create_case(&studio).await;
    assert_eq!(agents.as_array().unwrap().len(), 4);
    assert_ne!(id(&agents[0]), id(&other_agents[0]));
    let (code, workflow) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("/api/cases/{case}/workflow"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(workflow["intake_id"], agents[0]["id"]);
    assert_eq!(workflow["steps"].as_array().unwrap().len(), 2);
    assert_eq!(workflow["steps"][0]["agent_id"], agents[1]["id"]);
    assert_eq!(workflow["reviewer_id"], agents[3]["id"]);
    assert_eq!(workflow["editable"], true);

    let agent_id = id(&agents[0]);
    let path = format!("/api/cases/{case}/agents/{agent_id}");
    let profile = fixture
        .data
        .join(format!("profiles/{agent_id}/v1/profile.json"));
    let contents: Value = serde_json::from_slice(&fs::read(profile).unwrap()).unwrap();
    assert_eq!(contents["identity"]["id"], agent_id.to_string());
    let mut persona = agents[0]["persona"].clone();
    persona["tone"] = json!("Đi thẳng vào trọng tâm");
    let update = json!({"version": 1, "persona": persona, "engine": "codex"});
    let (code, revised) = fixture
        .call(&studio, Method::PUT, &path, Some(update.clone()))
        .await;
    assert_eq!(code, StatusCode::OK, "{revised}");
    assert_eq!(revised["version"], 2);
    assert_eq!(revised["engine"], "codex");
    let (code, _) = fixture
        .call(&studio, Method::PUT, &path, Some(update))
        .await;
    assert_eq!(code, StatusCode::CONFLICT);
    let (code, _) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("/api/cases/{other}/agents/{agent_id}"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, restored) = fixture
        .call(
            &studio,
            Method::POST,
            &format!("{path}/restore"),
            Some(json!({"version": 2, "restore_version": 1})),
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(restored["persona"], agents[0]["persona"]);
    assert_eq!(restored["version"], 3);

    drop(studio);
    let reopened = fixture.open(15);
    let (code, versions) = fixture
        .call(&reopened, Method::GET, &format!("{path}/versions"), None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(versions.as_array().unwrap().len(), 3);
    let (code, cases) = fixture
        .call(&reopened, Method::GET, "/api/cases", None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(cases.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn inputs_reject_link_escape_and_keep_original_folders() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, _) = fixture.create_case(&studio).await;
    let (code, files) = upload(&fixture, &studio, case, &["note.txt", "note.txt"]).await;
    assert_eq!(code, StatusCode::CREATED, "{files}");
    assert_ne!(id(&files[0]), id(&files[1]));
    let input_path = format!("/api/cases/{case}/inputs");
    let (code, _) = upload(&fixture, &studio, case, &["valid.txt", "../escape.txt"]).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, text) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("{input_path}/{}/preview", id(&files[0])),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(text["text"], "Tài liệu thử");

    let source = fixture.attachments.join("book");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("catalogue.txt"), "Tài liệu gắn ngoài").unwrap();
    symlink(&fixture.data, source.join("secret")).unwrap();
    symlink(&source, fixture.attachments.join("alias")).unwrap();
    for invalid in [
        fixture.attachments.join("alias"),
        fixture.data.clone(),
        source.join("../book"),
    ] {
        let (code, _) = fixture
            .call(
                &studio,
                Method::POST,
                &format!("{input_path}/folders"),
                Some(json!({"path": invalid})),
            )
            .await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
    }
    let (code, record) = fixture
        .call(
            &studio,
            Method::POST,
            &format!("{input_path}/folders"),
            Some(json!({"path": source})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{record}");
    let attachment = id(&record);
    let (code, text) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("{input_path}/{attachment}/preview?file=catalogue.txt"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(text["text"], "Tài liệu gắn ngoài");
    let (code, _) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("{input_path}/{attachment}/preview?file=secret/access-token"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = fixture
        .call(
            &studio,
            Method::DELETE,
            &format!("{input_path}/{attachment}"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    assert!(source.join("catalogue.txt").is_file());
    let (code, files) = fixture.call(&studio, Method::GET, &input_path, None).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(files.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn api_requires_owner_and_engine_list_hides_internal_configuration() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (code, _) = send(
        router(studio.clone()),
        Method::GET,
        "/api/cases",
        None,
        None,
        None,
    )
    .await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    let (code, _) = send(
        router(studio.clone()),
        Method::GET,
        "/api/cases",
        Some(&fixture.key()),
        Some("http://example.com"),
        None,
    )
    .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let response = router(studio.clone())
        .oneshot(
            Request::builder()
                .uri("/api/cases")
                .header("host", "example.test:8710")
                .header("authorization", format!("Bearer {}", fixture.key()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let (code, engines) = fixture
        .call(&studio, Method::GET, "/api/engines", None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(engines, json!(["claude", "antigravity"]));

    let (code, system) = fixture
        .call(&studio, Method::GET, "/api/system", None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(system["sandbox"], "bubblewrap");
    assert_eq!(system["engines"], json!(["claude", "antigravity"]));
    let check = async |engine: &str| {
        fixture
            .call(
                &studio,
                Method::POST,
                &format!("/api/engines/{engine}/check"),
                None,
            )
            .await
    };
    let (code, claude) = check("claude").await;
    assert_eq!(code, StatusCode::OK, "{claude}");
    assert_eq!(claude["ready"], true, "{claude}");
    assert!(
        !fixture
            .data
            .join("checks")
            .read_dir()
            .unwrap()
            .any(|_| true)
    );
    let (_, codex) = check("codex").await;
    assert_eq!(codex["ready"], false);
    assert!(
        codex["detail"]
            .as_str()
            .unwrap()
            .contains("chưa được khai báo")
    );
    // The fake login status says "not signed in"; no prompt is sent to Antigravity.
    let (_, antigravity) = check("antigravity").await;
    assert_eq!(antigravity["ready"], false);
    assert!(
        antigravity["detail"]
            .as_str()
            .unwrap()
            .contains("Chưa đăng nhập")
    );
    let (code, _) = check("internal").await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn runner_reserves_its_case_checks_output_and_records_exit_status() {
    let fixture = Fixture::new();
    let studio = fixture.open(1);
    let (case, agents) = fixture.create_case(&studio).await;
    let agent_id = id(&agents[0]);
    let run = studio
        .enqueue_run(task(case, agent_id, "slow"), "slow".into())
        .await
        .unwrap();
    let queued = studio
        .enqueue_run(task(case, agent_id, "normal"), "concurrent".into())
        .await
        .unwrap();
    assert_eq!(queued.status, RunStatus::Queued);
    assert_eq!(
        wait_run(&fixture, &studio, case, run.id).await,
        RunStatus::TimedOut
    );
    assert_eq!(
        wait_run(&fixture, &studio, case, queued.id).await,
        RunStatus::Succeeded
    );

    let db = rusqlite::Connection::open(fixture.data.join("studio.sqlite3")).unwrap();
    let stored: (String, u32) = db
        .query_row(
            "SELECT status, persona_version FROM runs WHERE id = ?1",
            [run.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(stored, ("timed_out".into(), 1));

    for (goal, expected) in [
        ("normal", RunStatus::Succeeded),
        ("missing", RunStatus::Failed),
        ("symlink", RunStatus::Failed),
        ("quota", RunStatus::QuotaExhausted),
        ("ambiguous", RunStatus::AuthOrQuota),
        ("login", RunStatus::NeedsLogin),
    ] {
        let run = studio
            .enqueue_run(task(case, agent_id, goal), goal.into())
            .await
            .unwrap();
        assert_eq!(
            wait_run(&fixture, &studio, case, run.id).await,
            expected,
            "{goal}"
        );
    }

    let path = format!("/api/cases/{case}/agents/{agent_id}");
    let update = json!({"version": 1, "persona": agents[0]["persona"], "engine": "antigravity"});
    assert_eq!(
        fixture
            .call(&studio, Method::PUT, &path, Some(update))
            .await
            .0,
        StatusCode::OK
    );
    let run = studio
        .enqueue_run(task(case, agent_id, "normal"), "antigravity".into())
        .await
        .unwrap();
    assert_eq!(
        wait_run(&fixture, &studio, case, run.id).await,
        RunStatus::NeedsLogin
    );
}

#[tokio::test]
async fn interrupted_input_updates_reconcile_after_restart() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, _) = fixture.create_case(&studio).await;
    let (code, files) = upload(&fixture, &studio, case, &["note.txt"]).await;
    assert_eq!(code, StatusCode::CREATED);
    let input = id(&files[0]);
    let inputs = fixture.workspace(case).join("inputs");
    let orphan = inputs.join(Uuid::new_v4().to_string());
    fs::create_dir(&orphan).unwrap();
    let trash = fixture.data.join("input-trash").join(case.to_string());
    fs::create_dir_all(&trash).unwrap();
    fs::rename(
        inputs.join(input.to_string()),
        trash.join(input.to_string()),
    )
    .unwrap();
    drop(studio);
    let studio = fixture.open(15);
    assert!(!orphan.exists());
    let (code, text) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("/api/cases/{case}/inputs/{input}/preview"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(text["text"], "Tài liệu thử");
}

#[tokio::test]
#[ignore = "requires the milestone 0 agent-ctl and Linux Bubblewrap"]
async fn real_agent_ctl_accepts_profile_and_reads_attached_folder_without_writing() {
    let mut fixture = Fixture::new();
    fixture.cli = std::env::var_os("STUDIO_TEST_AGENT_CTL")
        .map(PathBuf::from)
        .expect("set STUDIO_TEST_AGENT_CTL to the installed agent-ctl");
    let bin = fixture.dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let fake_engine = bin.join("sample-engine");
    executable(
        &fake_engine,
        r#"#!/bin/sh
set -eu
doc=$(find inputs -name catalogue.txt -type f)
test "$(cat "$doc")" = 'external fixture'
uploaded=$(find inputs -name uploaded.txt -type f)
test "$(cat "$uploaded")" = 'Tài liệu thử'
if touch "$(dirname "$doc")/unexpected.txt" || touch inputs/unexpected.txt || touch "$uploaded"; then
  exit 1
fi
test ! -e "$(dirname "$(dirname "$PWD")")/studio.sqlite3"
test ! -e "$(dirname "$doc")/host-secret/access-token"
for output in outputs/*; do
  printf 'Kết quả thử nghiệm\n' >"$output/result.md"
done
printf 'Đã đọc tài liệu được gắn.\n'
"#,
    );
    // Override the engine in the external config only. No provider or credentials are used.
    fs::write(&fixture.engines, format!(
        "[defaults]\nengine = \"claude\"\nsandbox_driver = \"bubblewrap\"\n[model_routing]\nenabled = false\n[security]\nmount_credentials = []\nallowed_env_vars = []\n[engines.claude]\nkind = \"generic\"\nbinary_path = \"{}\"\nargs = [\"{{prompt}}\"]\n", fake_engine.display(),
    )).unwrap();
    let studio = fixture.open(20);
    let (case, agents) = fixture.create_case(&studio).await;
    let source = fixture.attachments.join("book");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("catalogue.txt"), "external fixture").unwrap();
    assert_eq!(
        upload(&fixture, &studio, case, &["uploaded.txt"]).await.0,
        StatusCode::CREATED
    );
    symlink(&fixture.data, source.join("host-secret")).unwrap();

    let (code, attachment) = fixture
        .call(
            &studio,
            Method::POST,
            &format!("/api/cases/{case}/inputs/folders"),
            Some(json!({"path": source})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED);
    let run = studio
        .enqueue_run(
            task(case, id(&agents[0]), "Đọc danh mục và viết bản tóm tắt"),
            "bubblewrap".into(),
        )
        .await
        .unwrap();
    let id = run.id;
    assert_eq!(
        wait_run(&fixture, &studio, case, id).await,
        RunStatus::Succeeded
    );
    let workspace = fixture.workspace(case);
    assert!(workspace.join(format!("outputs/{id}/result.md")).is_file());
    assert!(!source.join("unexpected.txt").exists());
    assert!(!workspace.join("inputs/unexpected.txt").exists());
    assert_eq!(
        fs::read_dir(workspace.join(format!("inputs/{}", attachment["id"].as_str().unwrap())))
            .unwrap()
            .count(),
        0
    );
}

async fn wait_file(path: &Path) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !path.is_file() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("tiến trình đã ghi dấu chạy");
}

#[tokio::test]
async fn idempotency_and_cancel_cover_running_and_queued_work() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, agents) = fixture.create_case(&studio).await;
    let agent = id(&agents[0]);
    let goal = task(case, agent, "linger");
    let (one, retry) = tokio::join!(
        studio.enqueue_run(goal.clone(), "same".into()),
        studio.enqueue_run(goal, "same".into()),
    );
    let run = one.unwrap().id;
    assert_eq!(run, retry.unwrap().id);
    assert!(matches!(
        studio
            .enqueue_run(task(case, agent, "other goal"), "same".into())
            .await,
        Err(Error::Conflict(_))
    ));
    let heartbeat = fixture.workspace(case).join("heartbeat");
    wait_file(&heartbeat).await;

    let connection = router(studio.clone())
        .oneshot(
            Request::builder()
                .uri(format!("/api/cases/{case}/runs/{run}/events"))
                .header("host", "127.0.0.1:8710")
                .header("authorization", format!("Bearer {}", fixture.key()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mut stream = connection.into_body();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let frame = stream.frame().await.unwrap().unwrap();
            let text = String::from_utf8_lossy(frame.data_ref().unwrap());
            if text.contains("con đã chạy") {
                break;
            }
        }
    })
    .await
    .expect("nhận được log khi tiến trình vẫn chạy");
    drop(stream);

    let queued = studio
        .enqueue_run(task(case, agent, "linger"), "queued".into())
        .await
        .unwrap();
    assert_eq!(queued.queue_position, Some(1));
    let (code, state) = fixture
        .call(
            &studio,
            Method::POST,
            &format!("/api/cases/{case}/runs/{}/cancel", queued.id),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(state["status"], "cancelled");
    let next = studio
        .enqueue_run(task(case, agent, "normal"), "next".into())
        .await
        .unwrap();
    let (code, state) = fixture
        .call(
            &studio,
            Method::POST,
            &format!("/api/cases/{case}/runs/{run}/cancel"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(state["status"], "cancel_requested");
    assert_eq!(
        wait_run(&fixture, &studio, case, run).await,
        RunStatus::Cancelled
    );
    assert_eq!(
        wait_run(&fixture, &studio, case, next.id).await,
        RunStatus::Succeeded
    );
    let stopped_at = fs::metadata(&heartbeat).unwrap().len();
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert_eq!(fs::metadata(&heartbeat).unwrap().len(), stopped_at);
}

#[tokio::test]
async fn reconnect_replays_redacted_logs_and_caps_storage() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.engines,
        "[security]\nredact_secrets = ['configured-fixture-secret']\n",
    )
    .unwrap();
    let studio = fixture.open(15);
    let (case, agents) = fixture.create_case(&studio).await;
    let agent = id(&agents[0]);
    let run = studio
        .enqueue_run(task(case, agent, "logs"), "logs".into())
        .await
        .unwrap();
    let path = format!("/api/cases/{case}/runs/{}/events", run.id);
    let (code, _) = send(router(studio.clone()), Method::GET, &path, None, None, None).await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    let (code, _) = send(
        router(studio.clone()),
        Method::GET,
        &path,
        Some(&fixture.key()),
        Some("http://foreign.invalid"),
        None,
    )
    .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let connect = |after| {
        router(studio.clone()).oneshot(
            Request::builder()
                .uri(&path)
                .header("host", "127.0.0.1:8710")
                .header("authorization", format!("Bearer {}", fixture.key()))
                .header("last-event-id", after)
                .body(Body::empty())
                .unwrap(),
        )
    };
    let connection = connect("0").await.unwrap();
    assert_eq!(connection.headers()["content-type"], "text/event-stream");
    drop(connection);
    assert_eq!(
        wait_run(&fixture, &studio, case, run.id).await,
        RunStatus::Succeeded
    );
    let replay = connect("1").await.unwrap();
    let body = to_bytes(replay.into_body(), 65536).await.unwrap();
    let text = std::str::from_utf8(&body).unwrap();
    assert!(!text.contains("id: 1\n"));
    assert!(text.contains("event: log") && text.contains("event: state"));
    assert!(text.contains("đã che") && text.contains("cuối"));
    assert!(
        !text.contains("configured-fixture-secret")
            && !text.contains("opaque-fixture-credential")
            && !text.contains("fixture-private-key-line")
    );

    let noisy = studio
        .enqueue_run(task(case, agent, "noisy"), "noisy".into())
        .await
        .unwrap();
    assert_eq!(
        wait_run(&fixture, &studio, case, noisy.id).await,
        RunStatus::Succeeded
    );
    let db = rusqlite::Connection::open(fixture.data.join("studio.sqlite3")).unwrap();
    let (count, bytes): (u32, u32) = db
        .query_row(
            "SELECT count(*), sum(length(CAST(text AS BLOB))) FROM run_logs WHERE run_id = ?1",
            [noisy.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert!(count <= 4001 && bytes < 257 * 1024);
    let stored: String = db
        .query_row(
            "SELECT group_concat(text) FROM run_logs WHERE run_id = ?1",
            [run.id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        !stored.contains("fixture-secret")
            && !stored.contains("opaque-fixture-credential")
            && !stored.contains("fixture-private-key-line")
    );
}

#[tokio::test]
async fn resume_replays_the_same_request_with_its_own_identity() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, agents) = fixture.create_case(&studio).await;
    let run = studio
        .enqueue_run(task(case, id(&agents[0]), "quota"), "quota".into())
        .await
        .unwrap();
    assert_eq!(
        wait_run(&fixture, &studio, case, run.id).await,
        RunStatus::QuotaExhausted
    );
    let path = format!("/api/cases/{case}/runs/{}/resume", run.id);
    let resume = || {
        router(studio.clone()).oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(&path)
                .header("host", "127.0.0.1:8710")
                .header("idempotency-key", "resume-once")
                .header("authorization", format!("Bearer {}", fixture.key()))
                .body(Body::empty())
                .unwrap(),
        )
    };
    let response = resume().await.unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let created: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(created["resumed_from"], run.id.to_string());
    let resumed = id(&created);
    assert_ne!(run.id, resumed);
    assert_eq!(
        wait_run(&fixture, &studio, case, resumed).await,
        RunStatus::QuotaExhausted
    );
    let again: Value = serde_json::from_slice(
        &to_bytes(resume().await.unwrap().into_body(), 65536)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(id(&again), resumed);
}

#[tokio::test]
async fn studio_restart_cleans_up_a_running_namespace_and_preserves_logs() {
    let fixture = Fixture::new();
    let initial = fixture.open(15);
    let (case, agents) = fixture.create_case(&initial).await;
    drop(initial);
    let mut studio_process = tokio::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "crash_fixture_worker"])
        .env("STUDIO_CRASH_FIXTURE", fixture.dir.path())
        .env("STUDIO_CRASH_CASE", case.to_string())
        .env("STUDIO_CRASH_AGENT", id(&agents[0]).to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    let heartbeat = fixture.workspace(case).join("heartbeat");
    wait_file(&heartbeat).await;
    let db = rusqlite::Connection::open(fixture.data.join("studio.sqlite3")).unwrap();
    let (run, pid, boot): (Uuid, u32, Uuid) = db
        .query_row(
            "SELECT id, process_pid, server_id FROM runs WHERE case_id = ?1 AND status = 'running'",
            [case],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            let count: u32 = db
                .query_row(
                    "SELECT count(*) FROM run_logs WHERE run_id = ?1",
                    [run],
                    |row| row.get(0),
                )
                .unwrap();
            if count > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    studio_process.kill().await.unwrap();
    let recovered = fixture.open(15);
    assert_eq!(
        wait_run(&fixture, &recovered, case, run).await,
        RunStatus::Interrupted
    );
    let at = fs::metadata(&heartbeat).unwrap().len();
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert_eq!(fs::metadata(&heartbeat).unwrap().len(), at);
    let proc_stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok();
    assert!(proc_stat.is_none_or(|stat| {
        stat.rsplit_once(')')
            .unwrap()
            .1
            .trim_start()
            .starts_with('Z')
    }));
    let preserved: String = db
        .query_row(
            "SELECT text FROM run_logs WHERE run_id = ?1",
            [run],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(preserved, "con đã chạy");

    let next = recovered
        .enqueue_run(task(case, id(&agents[0]), "normal"), "after-restart".into())
        .await
        .unwrap();
    assert_eq!(
        wait_run(&fixture, &recovered, case, next.id).await,
        RunStatus::Succeeded
    );
    let new_boot: Uuid = db
        .query_row(
            "SELECT server_id FROM runs WHERE id = ?1",
            [next.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_ne!(boot, new_boot);
}

#[tokio::test]
async fn crash_fixture_worker() {
    let Some(root) = std::env::var_os("STUDIO_CRASH_FIXTURE").map(PathBuf::from) else {
        return;
    };
    let studio = Studio::open(Config {
        review_fixes: 2,
        data_dir: root.join("data"),
        attachment_root: root.join("attachments"),
        agent_ctl: root.join("agent-ctl"),
        engines_config: root.join("studio.toml"),
        antigravity_status: root.join("agy-status"),
        timeout: Duration::from_secs(30),
        port: 8710,
    })
    .unwrap();
    let case = std::env::var("STUDIO_CRASH_CASE").unwrap().parse().unwrap();
    let agent = std::env::var("STUDIO_CRASH_AGENT")
        .unwrap()
        .parse()
        .unwrap();
    studio
        .enqueue_run(task(case, agent, "linger"), "crash-worker".into())
        .await
        .unwrap();
    std::future::pending::<()>().await;
}

#[tokio::test]
async fn migration_keeps_previous_run_history() {
    let fixture = Fixture::new();
    fs::create_dir(&fixture.data).unwrap();
    fs::set_permissions(&fixture.data, fs::Permissions::from_mode(0o700)).unwrap();
    let case = Uuid::new_v4();
    let agent = Uuid::new_v4();
    let run = Uuid::new_v4();
    fs::create_dir_all(fixture.workspace(case).join("inputs")).unwrap();
    let mut db = rusqlite::Connection::open(fixture.data.join("studio.sqlite3")).unwrap();
    db.execute_batch(include_str!("../migrations/001_initial.sql"))
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    let date = "2026-12-11T00:00:00.000Z";
    let txn = db.transaction().unwrap();
    txn.execute(
        "INSERT INTO cases VALUES (?1, 'Hồ sơ cũ', '', ?2, ?2)",
        rusqlite::params![case, date],
    )
    .unwrap();
    txn.execute(
        "INSERT INTO agents VALUES (?1, ?2, 'intake', 1)",
        rusqlite::params![agent, case],
    )
    .unwrap();
    txn.execute(
        "INSERT INTO persona_versions VALUES (?1, 1, 'claude', '{}', ?2)",
        rusqlite::params![agent, date],
    )
    .unwrap();
    txn.execute(
        "INSERT INTO runs VALUES (?1, ?2, ?3, 1, 'succeeded', 0, ?4, ?4)",
        rusqlite::params![run, case, agent, date],
    )
    .unwrap();
    txn.commit().unwrap();
    drop(db);
    let migrated = fixture.open(15);
    let (code, state) = fixture
        .call(
            &migrated,
            Method::GET,
            &format!("/api/cases/{case}/runs/{run}"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{state}");
    assert_eq!(state["status"], "succeeded");
    assert_eq!(state["started_at"], date);
    assert_eq!(state["finished_at"], date);
}
