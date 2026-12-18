mod common;

use std::time::Duration;

use agent_workspace::{RunStatus, Studio, router};
use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use common::*;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

/// A case whose requirement is confirmed. Words in `note` steer the fake CLI.
async fn confirmed_case(fixture: &Fixture, studio: &Studio, note: &str) -> Uuid {
    let (case, _) = fixture.create_case(studio).await;
    confirm(fixture, studio, case, 0, note).await;
    case
}

/// Saves the requirement as the owner and confirms the new version.
async fn confirm(fixture: &Fixture, studio: &Studio, case: Uuid, base: u32, note: &str) {
    let content = format!(
        "## Bối cảnh\nQuán cà phê.\n## Mục tiêu\nTăng khách.\n## Danh sách yêu cầu\n\
         - YC-1: Đặt bàn trước {note}\n- YC-2: Nhắc lịch\n## Ràng buộc\nKhông có\n\
         ## Ngoài phạm vi\nKhông có\n## Câu hỏi mở\nKhông có"
    );
    let path = format!("/api/cases/{case}/requirements");
    let edit = json!({"base_version": base, "content": content});
    let (code, saved) = fixture.call(studio, Method::POST, &path, Some(edit)).await;
    assert!(code.is_success(), "{saved}");
    let path = format!("{path}/{}/confirm", base + 1);
    let (code, saved) = fixture.call(studio, Method::POST, &path, None).await;
    assert!(code.is_success(), "{saved}");
}

async fn run(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    key: &str,
    from: Option<&str>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/cases/{case}/workflow/run"))
        .header("host", "127.0.0.1:8710")
        .header("authorization", format!("Bearer {}", fixture.key()))
        .header("content-type", "application/json")
        .header("idempotency-key", key)
        .body(Body::from(json!({ "from": from }).to_string()))
        .unwrap();
    let response = router(studio.clone()).oneshot(request).await.unwrap();
    let code = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (code, serde_json::from_slice(&bytes).unwrap())
}

async fn get(fixture: &Fixture, studio: &Studio, path: String) -> Value {
    let (code, data) = fixture.call(studio, Method::GET, &path, None).await;
    assert_eq!(code, StatusCode::OK, "{data}");
    data
}

async fn statuses(fixture: &Fixture, studio: &Studio, case: Uuid) -> Vec<String> {
    let progress = progress(fixture, studio, case).await;
    progress["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["status"].as_str().unwrap().to_owned())
        .collect()
}

async fn progress(fixture: &Fixture, studio: &Studio, case: Uuid) -> Value {
    get(fixture, studio, format!("/api/cases/{case}/progress")).await
}

/// Waits until no run of the workflow is queued or running.
async fn settled(fixture: &Fixture, studio: &Studio, case: Uuid) -> Vec<String> {
    let busy = |status: &str| matches!(status, "queued" | "running" | "cancel_requested");
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            // One read, so that a hand-over between two runs cannot look like the end.
            let now = progress(fixture, studio, case).await;
            let steps = now["steps"].as_array().unwrap();
            let states: Vec<String> = steps
                .iter()
                .map(|step| step["status"].as_str().unwrap().to_owned())
                .collect();
            let reviewing = now["review"]["run"]["status"].as_str().is_some_and(busy);
            if !reviewing && !states.iter().any(|status| busy(status)) {
                return states;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("quy trình dừng lại")
}

/// What the case list says about a case.
async fn case_status(fixture: &Fixture, studio: &Studio, case: Uuid) -> String {
    get(fixture, studio, "/api/cases".into())
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == case.to_string())
        .and_then(|item| item["status"].as_str())
        .unwrap()
        .to_owned()
}

/// The document versions of a step, newest first.
async fn versions(fixture: &Fixture, studio: &Studio, case: Uuid, step: &str) -> Vec<u64> {
    let path = format!("/api/cases/{case}/documents/{step}");
    get(fixture, studio, path)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|document| document["version"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn one_press_writes_every_document_and_keeps_old_versions() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (unconfirmed, _) = fixture.create_case(&studio).await;
    let (code, problem) = run(&fixture, &studio, unconfirmed, "som", None).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
    assert_eq!(case_status(&fixture, &studio, unconfirmed).await, "talking");

    let case = confirmed_case(&fixture, &studio, "").await;
    assert_eq!(case_status(&fixture, &studio, case).await, "needs_you");
    assert_eq!(
        statuses(&fixture, &studio, case).await,
        ["waiting", "waiting"]
    );
    let (code, problem) = run(&fixture, &studio, case, "nhay-buoc", Some("strategy")).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");

    let (code, first) = run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{first}");
    let (_, again) = run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(id(&again), id(&first), "bấm hai lần chỉ chạy một lần");
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);

    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [1]);
    let documents = get(
        &fixture,
        &studio,
        format!("/api/cases/{case}/documents/strategy"),
    )
    .await;
    let content = documents[0]["content"].as_str().unwrap();
    assert!(content.contains("## Đề xuất và lý do") && content.contains("YC-2"));
    assert_eq!(documents[0]["requirement_version"], 1);
    assert!(
        !documents[0]["author"].as_str().unwrap().is_empty() && documents[0]["engine"] == "claude",
        "CN-37: who wrote each version ({})",
        documents[0]
    );

    let logs = get(
        &fixture,
        &studio,
        format!("/api/cases/{case}/runs/{}/logs", id(&first)),
    )
    .await;
    assert_eq!(logs["logs"][0]["text"], "đang soạn phan-tich.md");

    let (code, problem) = run(&fixture, &studio, case, "lan-nua", None).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");

    // A rerun of one step refreshes every step after it too.
    let (code, rerun) = run(&fixture, &studio, case, "lam-lai", Some("analysis")).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{rerun}");
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [2, 1]);
    assert_eq!(versions(&fixture, &studio, case, "strategy").await, [2, 1]);

    // A new confirmed requirement makes the documents out of date, not gone.
    confirm(&fixture, &studio, case, 1, "trước một ngày").await;
    assert_eq!(statuses(&fixture, &studio, case).await, ["stale", "stale"]);
    assert_eq!(case_status(&fixture, &studio, case).await, "stale");
    let (code, next) = run(&fixture, &studio, case, "cap-nhat", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{next}");
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(
        versions(&fixture, &studio, case, "strategy").await,
        [3, 2, 1]
    );
}

#[tokio::test]
async fn a_failed_check_or_spent_quota_stops_at_that_step_and_resumes_there() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    for (note, stopped, reason) in [
        ("quên-mục", "needs_user", Some("Bảng so sánh")),
        ("hết-lượt", "paused_quota", None),
    ] {
        let case = confirmed_case(&fixture, &studio, note).await;
        let (code, first) = run(&fixture, &studio, case, "chay", None).await;
        assert_eq!(code, StatusCode::ACCEPTED, "{first}");
        assert_eq!(settled(&fixture, &studio, case).await, ["done", stopped]);
        let progress = progress(&fixture, &studio, case).await;
        // A document that fails the automatic checks never reaches the reviewer.
        assert!(progress["review"]["run"].is_null(), "{progress}");
        if let Some(reason) = reason {
            let problem = progress["steps"][1]["run"]["problem"].as_str().unwrap();
            assert!(problem.contains(reason), "{problem}");
        }
        assert!(
            versions(&fixture, &studio, case, "strategy")
                .await
                .is_empty()
        );

        let (code, next) = run(&fixture, &studio, case, "chay-tiep", None).await;
        assert_eq!(code, StatusCode::ACCEPTED, "{next}");
        assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
        assert_eq!(versions(&fixture, &studio, case, "analysis").await, [1]);
    }
}

#[tokio::test]
async fn stop_ends_the_workflow_and_a_changed_requirement_is_not_built_upon() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "làm-chậm").await;
    let (code, first) = run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{first}");

    let strategy = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let progress = progress(&fixture, &studio, case).await;
            if progress["steps"][1]["status"] == "running" {
                return id(&progress["steps"][1]["run"]);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("bước chiến lược bắt đầu");
    assert_eq!(case_status(&fixture, &studio, case).await, "working");
    let (code, problem) = run(&fixture, &studio, case, "chen-ngang", Some("analysis")).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");

    let path = format!("/api/cases/{case}/runs/{strategy}/cancel");
    let (code, cancelled) = fixture.call(&studio, Method::POST, &path, None).await;
    assert!(code.is_success(), "{cancelled}");
    assert_eq!(
        wait_run(&fixture, &studio, case, strategy).await,
        RunStatus::Cancelled
    );
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["done", "cancelled"]
    );

    // The analysis of the old requirement may not feed a new strategy.
    confirm(&fixture, &studio, case, 1, "đổi ý").await;
    assert_eq!(
        statuses(&fixture, &studio, case).await,
        ["stale", "cancelled"]
    );
    let (code, problem) = run(&fixture, &studio, case, "chi-chien-luoc", Some("strategy")).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
    let (code, next) = run(&fixture, &studio, case, "lam-lai", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{next}");
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [2, 1]);
}

async fn post(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    action: &str,
    key: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/cases/{case}/workflow/{action}"))
        .header("host", "127.0.0.1:8710")
        .header("authorization", format!("Bearer {}", fixture.key()))
        .header("content-type", "application/json")
        .header("idempotency-key", key)
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router(studio.clone()).oneshot(request).await.unwrap();
    let code = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn documents(fixture: &Fixture, studio: &Studio, case: Uuid, step: &str) -> Value {
    get(
        fixture,
        studio,
        format!("/api/cases/{case}/documents/{step}"),
    )
    .await
}

#[tokio::test]
async fn a_rejected_document_is_fixed_twice_then_waits_for_the_owner() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "khó-tính").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["passed", "needs_user"]
    );
    let now = progress(&fixture, &studio, case).await;
    assert_eq!(now["steps"][1]["report_passed"], false);
    assert_eq!(now["decidable"], true);
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [1]);
    assert_eq!(
        versions(&fixture, &studio, case, "strategy").await,
        [3, 2, 1]
    );
    let strategy = documents(&fixture, &studio, case, "strategy").await;
    let review = &strategy[0]["review"];
    assert_eq!(review["passed"], false);
    assert_eq!(review["criteria"][0]["reason"], "Thiếu phương án rẻ.");
    assert_eq!(review["sha256"].as_str().unwrap().len(), 64);
    let revised = strategy[0]["content"].as_str().unwrap();
    assert!(revised.contains("Thiếu phương án rẻ."), "{revised}");

    // Asking again allows the same number of fixes again.
    run(&fixture, &studio, case, "chay-tiep", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["passed", "needs_user"]
    );
    assert_eq!(versions(&fixture, &studio, case, "strategy").await.len(), 6);

    // The owner may accept what the reviewer turned down.
    let accept = json!({"accept": true});
    let (code, problem) = post(&fixture, &studio, case, "decision", "", accept.clone()).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{problem}");
    assert_eq!(
        statuses(&fixture, &studio, case).await,
        ["accepted", "accepted"]
    );
    assert_eq!(case_status(&fixture, &studio, case).await, "done");
    assert_eq!(
        progress(&fixture, &studio, case).await["decision_expired"],
        false
    );

    // Acceptance is about these versions only.
    confirm(&fixture, &studio, case, 1, "đổi ý").await;
    assert_eq!(statuses(&fixture, &studio, case).await, ["stale", "stale"]);
    assert_eq!(
        progress(&fixture, &studio, case).await["decision_expired"],
        true
    );
    let (code, problem) = post(&fixture, &studio, case, "decision", "", accept).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
}

#[tokio::test]
async fn an_unusable_report_leaves_the_documents_unreviewed() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "chấm-hỏng").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["unreviewed", "unreviewed"]
    );
    let now = progress(&fixture, &studio, case).await;
    assert_eq!(now["review"]["run"]["status"], "failed");
    let problem = now["review"]["run"]["problem"].as_str().unwrap();
    assert!(problem.contains("sai định dạng"), "{problem}");
    assert!(documents(&fixture, &studio, case, "analysis").await[0]["review"].is_null());

    // Only the review runs again; the documents stay.
    run(&fixture, &studio, case, "cham-lai", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [1]);
    assert_eq!(versions(&fixture, &studio, case, "strategy").await, [1]);
}

#[tokio::test]
async fn the_owner_asks_for_a_change_or_drops_the_result() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);

    let empty = json!({"step": "strategy", "note": "  "});
    let (code, _) = post(&fixture, &studio, case, "revise", "rong", empty).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let note = json!({"step": "strategy", "note": "Thêm phương án chi phí thấp"});
    let (code, first) = post(&fixture, &studio, case, "revise", "sua", note.clone()).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{first}");
    let (_, again) = post(&fixture, &studio, case, "revise", "sua", note).await;
    assert_eq!(id(&again), id(&first));
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [1]);
    let strategy = documents(&fixture, &studio, case, "strategy").await;
    let revised = strategy[0]["content"].as_str().unwrap();
    assert!(revised.contains("chi phí thấp"), "{revised}");
    assert_eq!(strategy[1]["decision"]["verdict"], "revise");
    assert_eq!(strategy[0]["review"]["passed"], true);

    let drop = json!({"accept": false});
    let (code, problem) = post(&fixture, &studio, case, "decision", "", drop).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{problem}");
    assert_eq!(
        statuses(&fixture, &studio, case).await,
        ["rejected", "rejected"]
    );
    assert_eq!(case_status(&fixture, &studio, case).await, "rejected");
    let (code, problem) = run(&fixture, &studio, case, "bo-roi", None).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
}

/// What the case waits for the owner to do, as kinds.
async fn waiting(fixture: &Fixture, studio: &Studio, case: Uuid) -> Vec<String> {
    get(fixture, studio, format!("/api/cases/{case}")).await["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap().to_owned())
        .collect()
}

async fn reshape(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    body: Value,
) -> (StatusCode, Value) {
    fixture
        .call(
            studio,
            Method::PUT,
            &format!("/api/cases/{case}/workflow"),
            Some(body),
        )
        .await
}

#[tokio::test]
async fn the_owner_reshapes_the_workflow() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, agents) = fixture.create_case(&studio).await;
    let (_, strangers) = fixture.create_case(&studio).await;
    let [analyst, strategist, reviewer] = [&agents[1], &agents[2], &agents[3]].map(id);

    for invalid in [
        json!({"steps": [{"agent_id": analyst}], "reviewer_id": reviewer}),
        json!({"steps": [{"step": "analysis", "agent_id": analyst, "max_fixes": 6}],
               "reviewer_id": reviewer}),
        json!({"steps": [{"step": "analysis", "agent_id": analyst, "inputs": [0]}],
               "reviewer_id": reviewer}),
        json!({"steps": [{"step": "analysis", "agent_id": analyst, "title": "a\nb"}],
               "reviewer_id": reviewer}),
        json!({"steps": [
            {"step": "analysis", "agent_id": analyst},
            {"step": "analysis", "agent_id": analyst}
        ], "reviewer_id": reviewer}),
        json!({"steps": [{"step": "analysis", "agent_id": id(&strangers[1])}],
               "reviewer_id": reviewer}),
        json!({"steps": [{"step": "analysis", "agent_id": analyst, "sections": ["Tác nhân"]}],
               "reviewer_id": reviewer}),
        json!({"steps": [{"step": "launch", "agent_id": analyst}], "reviewer_id": reviewer}),
    ] {
        let (code, problem) = reshape(&fixture, &studio, case, invalid.clone()).await;
        assert!(code.is_client_error(), "{invalid}: {problem}");
    }

    // Stop after the analysis, so the owner reads it before the strategy is written.
    let (code, shape) = reshape(
        &fixture,
        &studio,
        case,
        json!({"steps": [
        {"step": "analysis", "agent_id": analyst, "pause": true},
        {"step": "strategy", "agent_id": strategist}
    ], "reviewer_id": reviewer}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    assert_eq!(shape["steps"][0]["pause"], true);
    assert_eq!(waiting(&fixture, &studio, case).await, Vec::<String>::new());
    confirm(&fixture, &studio, case, 0, "").await;
    assert_eq!(waiting(&fixture, &studio, case).await, ["run"]);
    let (code, first) = run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{first}");
    assert_eq!(settled(&fixture, &studio, case).await, ["done", "waiting"]);
    assert_eq!(waiting(&fixture, &studio, case).await, ["run"]);
    let (code, next) = run(&fixture, &studio, case, "tiep", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{next}");
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(waiting(&fixture, &studio, case).await, ["decide"]);

    // A one-step workflow is valid, and the owner's own section is required from then on.
    let (code, shape) = reshape(
        &fixture,
        &studio,
        case,
        json!({"steps": [
        {"step": "analysis", "agent_id": analyst, "sections": ["Ngân sách"]}
    ], "reviewer_id": reviewer}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    assert_eq!(statuses(&fixture, &studio, case).await, ["passed"]);
    let (code, again) = run(&fixture, &studio, case, "lai", Some("analysis")).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{again}");
    assert_eq!(settled(&fixture, &studio, case).await, ["needs_user"]);
    let problem = progress(&fixture, &studio, case).await["steps"][0]["run"]["problem"].clone();
    assert!(problem.as_str().unwrap().contains("Ngân sách"), "{problem}");
    assert_eq!(waiting(&fixture, &studio, case).await, ["fix"]);
    assert_eq!(versions(&fixture, &studio, case, "strategy").await, [1]);
}

#[tokio::test]
async fn the_owner_adds_steps_that_read_only_what_they_need() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, agents) = fixture.create_case(&studio).await;
    let [analyst, strategist, reviewer] = [&agents[1], &agents[2], &agents[3]].map(id);

    // CN-20: a second analysis with its own name, read by the strategy alone.
    let (code, shape) = reshape(
        &fixture,
        &studio,
        case,
        json!({"steps": [
            {"step": "analysis", "agent_id": analyst},
            {"kind": "analysis", "agent_id": strategist, "title": " Phân tích rủi ro ",
             "inputs": []},
            {"step": "strategy", "agent_id": strategist, "inputs": [1, 1]}
        ], "reviewer_id": reviewer}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    assert_eq!(shape["steps"][1]["step"], "analysis-2");
    assert_eq!(shape["steps"][1]["title"], "Phân tích rủi ro");
    assert_eq!(shape["steps"][2]["inputs"], json!([1]));
    assert_eq!(shape["default_fixes"], 2);
    confirm(&fixture, &studio, case, 0, "chỉ-rủi-ro").await;
    let now = progress(&fixture, &studio, case).await;
    assert_eq!(now["steps"][1]["title"], "Phân tích rủi ro");
    assert_eq!(now["steps"][1]["step"], "analysis-2");
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["passed", "passed", "passed"]
    );
    assert_eq!(versions(&fixture, &studio, case, "analysis-2").await, [1]);

    // The strategy does not read the first analysis, so writing that again leaves it be.
    run(&fixture, &studio, case, "lai", Some("analysis")).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["passed", "passed", "passed"]
    );
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [2, 1]);
    assert_eq!(versions(&fixture, &studio, case, "strategy").await, [1]);

    // A removed step that comes back is a new step, and so is a step on another template.
    let (code, shape) = reshape(
        &fixture,
        &studio,
        case,
        json!({"steps": [
            {"step": "analysis-2", "kind": "strategy", "agent_id": strategist},
            {"kind": "analysis", "agent_id": analyst}
        ], "reviewer_id": reviewer}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    assert_eq!(shape["steps"][0]["step"], "strategy-2");
    assert_eq!(shape["steps"][1]["step"], "analysis-3");
    assert_eq!(
        statuses(&fixture, &studio, case).await,
        ["waiting", "waiting"]
    );

    // CN-26: no fixes at all, so a rejected strategy goes straight to the owner.
    let case = confirmed_case(&fixture, &studio, "khó-tính").await;
    let agents = get(&fixture, &studio, format!("/api/cases/{case}/agents")).await;
    let [analyst, strategist, reviewer] = [&agents[1], &agents[2], &agents[3]].map(id);
    let (code, shape) = reshape(
        &fixture,
        &studio,
        case,
        json!({"steps": [
            {"step": "analysis", "agent_id": analyst},
            {"step": "strategy", "agent_id": strategist, "max_fixes": 0}
        ], "reviewer_id": reviewer}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["passed", "needs_user"]
    );
    assert_eq!(versions(&fixture, &studio, case, "strategy").await, [1]);

    // A workflow of only the conversation is done once the requirement is confirmed.
    let (case, agents) = fixture.create_case(&studio).await;
    let body = json!({"steps": [], "reviewer_id": id(&agents[3])});
    let (code, shape) = reshape(&fixture, &studio, case, body).await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    assert_eq!(case_status(&fixture, &studio, case).await, "talking");
    confirm(&fixture, &studio, case, 0, "").await;
    assert_eq!(
        statuses(&fixture, &studio, case).await,
        Vec::<String>::new()
    );
    assert_eq!(case_status(&fixture, &studio, case).await, "done");
    assert_eq!(waiting(&fixture, &studio, case).await, Vec::<String>::new());
    let (code, problem) = run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
}

#[tokio::test]
async fn cases_are_renamed_archived_and_deleted() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (kept, _) = fixture.create_case(&studio).await;
    let case = confirmed_case(&fixture, &studio, "làm-chậm").await;
    let path = format!("/api/cases/{case}");
    let listed = |archived: bool| {
        let fixture = &fixture;
        let studio = &studio;
        async move {
            let list = get(fixture, studio, format!("/api/cases?archived={archived}")).await;
            list.as_array().unwrap().iter().map(id).collect::<Vec<_>>()
        }
    };

    let (code, problem) = fixture
        .call(&studio, Method::PATCH, &path, Some(json!({"name": "  "})))
        .await;
    assert_eq!(code, StatusCode::BAD_REQUEST, "{problem}");
    let edit = json!({"name": "Quán mới", "archived": true});
    let (code, edited) = fixture
        .call(&studio, Method::PATCH, &path, Some(edit))
        .await;
    assert_eq!(code, StatusCode::OK, "{edited}");
    assert_eq!(edited["name"], "Quán mới");
    assert!(edited["archived_at"].is_string());
    assert_eq!(listed(false).await, [kept]);
    assert_eq!(listed(true).await, [case]);
    // Archived still opens and works.
    assert_eq!(
        get(&fixture, &studio, path.clone()).await["name"],
        "Quán mới"
    );
    let (code, back) = fixture
        .call(
            &studio,
            Method::PATCH,
            &path,
            Some(json!({"archived": false})),
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{back}");
    assert!(back["archived_at"].is_null());
    assert_eq!(listed(true).await, Vec::<Uuid>::new());

    // An attached folder outside Studio survives the deletion.
    let source = fixture.attachments.join("ho-so");
    std::fs::create_dir(&source).unwrap();
    std::fs::write(source.join("ghi-chu.txt"), "giữ lại").unwrap();
    let (code, record) = fixture
        .call(
            &studio,
            Method::POST,
            &format!("{path}/inputs/folders"),
            Some(json!({"path": source})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{record}");

    let (code, first) = run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{first}");
    let strategy = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let progress = progress(&fixture, &studio, case).await;
            if progress["steps"][1]["status"] == "running" {
                return id(&progress["steps"][1]["run"]);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("bước chiến lược bắt đầu");
    let confirm_name = json!({"name": "Quán mới"});
    let (code, problem) = fixture
        .call(&studio, Method::DELETE, &path, Some(confirm_name.clone()))
        .await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
    let cancel = format!("{path}/runs/{strategy}/cancel");
    let (code, cancelled) = fixture.call(&studio, Method::POST, &cancel, None).await;
    assert!(code.is_success(), "{cancelled}");
    wait_run(&fixture, &studio, case, strategy).await;
    settled(&fixture, &studio, case).await;

    let (code, problem) = fixture
        .call(
            &studio,
            Method::DELETE,
            &path,
            Some(json!({"name": "Quán"})),
        )
        .await;
    assert_eq!(code, StatusCode::BAD_REQUEST, "{problem}");
    let run_dir = fixture.data.join("runs").join(id(&first).to_string());
    assert!(run_dir.exists());
    let (code, gone) = fixture
        .call(&studio, Method::DELETE, &path, Some(confirm_name))
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{gone}");
    let (code, _) = fixture.call(&studio, Method::GET, &path, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    assert!(!fixture.workspace(case).exists());
    assert!(!run_dir.exists());
    assert_eq!(
        std::fs::read_to_string(source.join("ghi-chu.txt")).unwrap(),
        "giữ lại"
    );
    assert_eq!(listed(false).await, [kept]);
    assert!(fixture.workspace(kept).exists());
}

#[tokio::test]
async fn secrets_are_masked_where_the_owner_reads_them() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let key = "sk-abcdefghijklmnop12";
    let case = confirmed_case(&fixture, &studio, &format!("dùng khóa {key}")).await;

    let versions = get(&fixture, &studio, format!("/api/cases/{case}/requirements")).await;
    let content = versions[0]["content"].as_str().unwrap();
    assert!(content.contains("dùng khóa [đã che]\n"), "{content}");
    assert!(!versions.to_string().contains(key));
    let chat = get(&fixture, &studio, format!("/api/cases/{case}/conversation")).await;
    assert!(!chat.to_string().contains(key));
    let stored = rusqlite::Connection::open(fixture.data.join("studio.sqlite3")).unwrap();
    let original: String = stored
        .query_row("SELECT content FROM requirement_versions", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(
        original.contains(key),
        "the stored version keeps the owner's text"
    );
}

#[tokio::test]
async fn templates_shape_new_cases_and_leave_old_ones_alone() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (first, first_team) = fixture.create_case(&studio).await;

    // CN-50: the owner changes the analyst of the team template.
    let mut persona = first_team[1]["persona"].clone();
    persona["name"] = json!("Nhà phân tích riêng");
    for (path, engine, expected) in [
        ("tu-van/ceo", "claude", StatusCode::NOT_FOUND),
        ("marketing/analysis", "claude", StatusCode::NOT_FOUND),
        ("ban-hang/analysis", "claude", StatusCode::NOT_FOUND),
        ("tu-van/analysis", "gpt", StatusCode::BAD_REQUEST),
    ] {
        let (code, problem) = fixture
            .call(
                &studio,
                Method::PUT,
                &format!("/api/team-template/{path}"),
                Some(json!({"engine": engine, "persona": persona})),
            )
            .await;
        assert_eq!(code, expected, "{path}: {problem}");
    }
    let (code, saved) = fixture
        .call(
            &studio,
            Method::PUT,
            "/api/team-template/tu-van/analysis",
            Some(json!({"engine": "codex", "model": "gpt-6.2-sol", "persona": persona})),
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["model"], "gpt-6.2-sol");
    let teams = get(&fixture, &studio, "/api/team-template".into()).await;
    assert_eq!(teams[0]["id"], "tu-van");
    assert_eq!(teams[0]["steps"], json!(["analysis", "strategy"]));
    let team = &teams[0]["agents"];
    assert_eq!(team[1]["persona"]["name"], "Nhà phân tích riêng");
    assert!(team[1]["updated_at"].is_string());
    assert!(team[0]["updated_at"].is_null());

    let (second, second_team) = fixture.create_case(&studio).await;
    assert_eq!(second_team[1]["persona"]["name"], "Nhà phân tích riêng");
    assert_eq!(second_team[1]["engine"], "codex");
    assert_eq!(second_team[1]["model"], "gpt-6.2-sol");
    assert!(second_team[0]["model"].is_null());
    let first_now = get(&fixture, &studio, format!("/api/cases/{first}/agents")).await;
    assert_eq!(first_now[1]["persona"], first_team[1]["persona"]);
    assert_eq!(first_now[1]["engine"], "claude");

    // CN-21: save the first case's workflow, then start a new case from it.
    let [analyst, strategist] = [&first_team[1], &first_team[2]].map(id);
    let (code, shape) = reshape(
        &fixture,
        &studio,
        first,
        json!({"steps": [
            {"step": "strategy", "agent_id": strategist, "pause": true, "sections": ["Ngân sách"]}
        ], "reviewer_id": analyst}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{shape}");
    let save = |name: &'static str| {
        let fixture = &fixture;
        let studio = &studio;
        async move {
            fixture
                .call(
                    studio,
                    Method::POST,
                    &format!("/api/cases/{first}/workflow/template"),
                    Some(json!({"name": name})),
                )
                .await
        }
    };
    let (code, template) = save(" Chỉ chiến lược ").await;
    assert_eq!(code, StatusCode::CREATED, "{template}");
    assert_eq!(template["name"], "Chỉ chiến lược");
    assert_eq!(template["reviewer"], "analysis");
    assert_eq!(template["team"], "tu-van");
    assert_eq!(save("chỉ CHIẾN lược").await.0, StatusCode::CONFLICT);
    assert_eq!(save("  ").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        get(&fixture, &studio, "/api/workflow-templates".into()).await,
        json!([template])
    );

    let (code, third) = fixture
        .call(
            &studio,
            Method::POST,
            "/api/cases",
            Some(json!({"name": "Theo mẫu", "workflow_template": template["id"]})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{third}");
    let third = id(&third);
    let third_team = get(&fixture, &studio, format!("/api/cases/{third}/agents")).await;
    let workflow = get(&fixture, &studio, format!("/api/cases/{third}/workflow")).await;
    assert_eq!(
        workflow["steps"],
        json!([{"step": "strategy", "kind": "strategy", "agent_id": third_team[2]["id"],
                "title": null, "inputs": null, "pause": true, "sections": ["Ngân sách"],
                "max_fixes": null}])
    );
    assert_eq!(workflow["reviewer_id"], third_team[1]["id"]);
    assert_eq!(workflow["intake_id"], third_team[0]["id"]);

    // Deleting the template, or putting Studio's persona back, changes no case.
    let template_id = template["id"].as_str().unwrap();
    let path = format!("/api/workflow-templates/{template_id}");
    assert_eq!(
        fixture.call(&studio, Method::DELETE, &path, None).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        fixture.call(&studio, Method::DELETE, &path, None).await.0,
        StatusCode::NOT_FOUND
    );
    let (code, _) = fixture
        .call(
            &studio,
            Method::POST,
            "/api/cases",
            Some(json!({"name": "Mẫu đã xóa", "workflow_template": template_id})),
        )
        .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert_eq!(
        get(&fixture, &studio, format!("/api/cases/{third}/workflow")).await,
        workflow
    );
    let (code, reset) = fixture
        .call(
            &studio,
            Method::DELETE,
            "/api/team-template/tu-van/analysis",
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{reset}");
    assert_eq!(reset["persona"], first_team[1]["persona"]);
    assert!(reset["updated_at"].is_null());
    let second_now = get(&fixture, &studio, format!("/api/cases/{second}/agents")).await;
    assert_eq!(second_now, second_team);
}

#[tokio::test]
async fn other_teams_bring_their_own_roles_and_steps() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let create = |body: Value| {
        let fixture = &fixture;
        let studio = &studio;
        async move {
            fixture
                .call(studio, Method::POST, "/api/cases", Some(body))
                .await
        }
    };
    let (code, problem) = create(json!({"name": "Lạ", "team": "ban-hang"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST, "{problem}");

    let teams = get(&fixture, &studio, "/api/team-template".into()).await;
    let ids: Vec<&str> = teams
        .as_array()
        .unwrap()
        .iter()
        .map(|team| team["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["tu-van", "marketing", "social", "phan-mem"]);
    assert_eq!(teams[2]["steps"], json!(["market", "channel"]));

    for (team, steps, file) in [
        (
            "marketing",
            ["market", "campaign"],
            "Đo lường và điều chỉnh",
        ),
        ("social", ["market", "channel"], "Trụ cột nội dung"),
    ] {
        let (code, case) = create(json!({"name": team, "team": team})).await;
        assert_eq!(code, StatusCode::CREATED, "{case}");
        assert_eq!(case["team"], team);
        let case = id(&case);
        let agents = get(&fixture, &studio, format!("/api/cases/{case}/agents")).await;
        let slots: Vec<&str> = agents
            .as_array()
            .unwrap()
            .iter()
            .map(|agent| agent["slot"].as_str().unwrap())
            .collect();
        assert_eq!(slots, ["intake", steps[0], steps[1], "reviewer"]);
        let workflow = get(&fixture, &studio, format!("/api/cases/{case}/workflow")).await;
        let shape: Vec<(&str, &Value)> = workflow["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| (step["kind"].as_str().unwrap(), &step["agent_id"]))
            .collect();
        assert_eq!(
            shape,
            [(steps[0], &agents[1]["id"]), (steps[1], &agents[2]["id"])]
        );

        confirm(&fixture, &studio, case, 0, "").await;
        let (code, started) = run(&fixture, &studio, case, team, None).await;
        assert_eq!(code, StatusCode::ACCEPTED, "{started}");
        assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
        let documents = get(
            &fixture,
            &studio,
            format!("/api/cases/{case}/documents/{}", steps[1]),
        )
        .await;
        assert!(documents[0]["content"].as_str().unwrap().contains(file));
    }

    // A workflow template belongs to the team of the case it came from.
    let (_, first) = create(json!({"name": "Tư vấn"})).await;
    let path = format!("/api/cases/{}/workflow/template", id(&first));
    let (code, template) = fixture
        .call(
            &studio,
            Method::POST,
            &path,
            Some(json!({"name": "Mặc định"})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{template}");
    let (code, problem) =
        create(json!({"name": "Lẫn", "team": "social", "workflow_template": template["id"]})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST, "{problem}");
    let (code, case) =
        create(json!({"name": "Theo mẫu", "workflow_template": template["id"]})).await;
    assert_eq!(code, StatusCode::CREATED, "{case}");
    assert_eq!(case["team"], "tu-van");
}

/// Turns on the pause of one step of the advisory workflow.
async fn pause_at(fixture: &Fixture, studio: &Studio, case: Uuid, step: &str) {
    let agents = get(fixture, studio, format!("/api/cases/{case}/agents")).await;
    let body = json!({"steps": [
        {"step": "analysis", "agent_id": id(&agents[1]), "pause": step == "analysis"},
        {"step": "strategy", "agent_id": id(&agents[2]), "pause": step == "strategy"}
    ], "reviewer_id": id(&agents[3])});
    let (code, problem) = reshape(fixture, studio, case, body).await;
    assert!(code.is_success(), "{problem}");
}

async fn held(fixture: &Fixture, studio: &Studio, case: Uuid) -> Vec<bool> {
    progress(fixture, studio, case).await["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["held"].as_bool().unwrap())
        .collect()
}

#[tokio::test]
async fn a_pause_holds_only_a_fresh_step() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "").await;
    pause_at(&fixture, &studio, case, "analysis").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["done", "waiting"]);
    assert_eq!(held(&fixture, &studio, case).await, [true, false]);

    // A change asked for at the pause is written, and Studio still waits there.
    let note = json!({"step": "analysis", "note": "thêm ca sử dụng"});
    let (code, problem) = post(&fixture, &studio, case, "revise", "sua", note).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{problem}");
    assert_eq!(settled(&fixture, &studio, case).await, ["done", "waiting"]);
    assert_eq!(versions(&fixture, &studio, case, "analysis").await, [2, 1]);
    assert_eq!(held(&fixture, &studio, case).await, [true, false]);

    run(&fixture, &studio, case, "chay-tiep", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(held(&fixture, &studio, case).await, [false, false]);

    // Rewriting a finished set after a changed requirement does not stop again.
    confirm(&fixture, &studio, case, 1, "đổi ý").await;
    run(&fixture, &studio, case, "chay-lai", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["passed", "passed"]);
    assert_eq!(
        versions(&fixture, &studio, case, "analysis").await,
        [3, 2, 1]
    );
    assert_eq!(versions(&fixture, &studio, case, "strategy").await, [2, 1]);
}

#[tokio::test]
async fn a_reviewer_fix_of_a_paused_step_does_not_stop() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "khó-tính").await;
    pause_at(&fixture, &studio, case, "strategy").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["done", "done"]);
    assert_eq!(held(&fixture, &studio, case).await, [false, true]);

    run(&fixture, &studio, case, "cham", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["passed", "needs_user"]
    );
    assert_eq!(
        versions(&fixture, &studio, case, "strategy").await,
        [3, 2, 1]
    );
    assert_eq!(held(&fixture, &studio, case).await, [false, false]);
}

const SOFTWARE_STEPS: [&str; 5] = ["analysis", "backlog", "architecture", "design", "plan"];

async fn software_case(fixture: &Fixture, studio: &Studio) -> Uuid {
    let body = json!({"name": "Phần mềm", "team": "phan-mem"});
    let (code, case) = fixture
        .call(studio, Method::POST, "/api/cases", Some(body))
        .await;
    assert_eq!(code, StatusCode::CREATED, "{case}");
    let case = id(&case);
    confirm(fixture, studio, case, 0, "").await;
    case
}

/// The criteria the reviewer was held to for a step's newest document.
async fn judged_by(fixture: &Fixture, studio: &Studio, case: Uuid, step: &str) -> Vec<String> {
    documents(fixture, studio, case, step).await[0]["review"]["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["title"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_software_team_stops_twice_then_finishes() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = software_case(&fixture, &studio).await;
    let workflow = get(&fixture, &studio, format!("/api/cases/{case}/workflow")).await;
    let shape: Vec<(&str, bool)> = workflow["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| {
            (
                step["step"].as_str().unwrap(),
                step["pause"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        SOFTWARE_STEPS
            .into_iter()
            .zip([false, true, true, false, false])
            .collect::<Vec<_>>()
    );

    run(&fixture, &studio, case, "mot", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["done", "done", "waiting", "waiting", "waiting"]
    );
    run(&fixture, &studio, case, "hai", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["done", "done", "done", "waiting", "waiting"]
    );
    run(&fixture, &studio, case, "ba", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["passed"; 5]);

    let architecture = judged_by(&fixture, &studio, case, "architecture").await;
    assert!(
        architecture.contains(&"Khớp mã".to_owned()),
        "{architecture:?}"
    );
    assert!(architecture.contains(&"So sánh được mất".to_owned()));
    let design = judged_by(&fixture, &studio, case, "design").await;
    assert!(design.contains(&"Khớp mã".to_owned()), "{design:?}");
    let plan = judged_by(&fixture, &studio, case, "plan").await;
    assert!(!plan.contains(&"Khớp mã".to_owned()), "{plan:?}");
}

#[tokio::test]
async fn the_software_team_runs_through_without_pauses() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = software_case(&fixture, &studio).await;
    let agents = get(&fixture, &studio, format!("/api/cases/{case}/agents")).await;
    let steps: Vec<Value> = SOFTWARE_STEPS
        .iter()
        .enumerate()
        .map(|(index, step)| json!({"step": step, "agent_id": id(&agents[index + 1])}))
        .collect();
    let body = json!({"steps": steps, "reviewer_id": id(&agents[6])});
    let (code, problem) = reshape(&fixture, &studio, case, body).await;
    assert!(code.is_success(), "{problem}");
    run(&fixture, &studio, case, "mot", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["passed"; 5]);
}

#[tokio::test]
async fn a_pause_ends_once_the_reviewer_was_asked_even_without_a_report() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "chấm-hỏng").await;
    pause_at(&fixture, &studio, case, "strategy").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["done", "done"]);
    run(&fixture, &studio, case, "cham", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["unreviewed", "unreviewed"]
    );
    assert_eq!(held(&fixture, &studio, case).await, [false, false]);
}

#[tokio::test]
async fn a_rejected_middle_step_is_fixed_without_stopping_at_its_pause() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let case = confirmed_case(&fixture, &studio, "chê-phân-tích").await;
    pause_at(&fixture, &studio, case, "analysis").await;
    run(&fixture, &studio, case, "chay", None).await;
    assert_eq!(settled(&fixture, &studio, case).await, ["done", "waiting"]);
    run(&fixture, &studio, case, "chay-tiep", None).await;
    assert_eq!(
        settled(&fixture, &studio, case).await,
        ["needs_user", "passed"]
    );
    assert_eq!(
        versions(&fixture, &studio, case, "analysis").await,
        [3, 2, 1]
    );
    assert_eq!(
        versions(&fixture, &studio, case, "strategy").await,
        [3, 2, 1]
    );
}
