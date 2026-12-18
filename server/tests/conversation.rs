mod common;

use agent_workspace::{RunStatus, Studio, router, with_web};
use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use common::*;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

async fn post_message(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    key: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/cases/{case}/messages"))
        .header("host", "127.0.0.1:8710")
        .header("authorization", format!("Bearer {}", fixture.key()))
        .header("content-type", "application/json")
        .header("idempotency-key", key)
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = agent_workspace::router(studio.clone())
        .oneshot(request)
        .await
        .unwrap();
    let code = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (code, serde_json::from_slice(&bytes).unwrap())
}

async fn say(fixture: &Fixture, studio: &Studio, case: Uuid, text: &str) -> Uuid {
    let (code, run) = post_message(
        fixture,
        studio,
        case,
        text_key(text).as_str(),
        json!({ "text": text }),
    )
    .await;
    assert_eq!(code, StatusCode::ACCEPTED, "{run}");
    id(&run)
}

/// Header values must be ASCII.
fn text_key(text: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_OID, text.as_bytes()).to_string()
}

async fn conversation(fixture: &Fixture, studio: &Studio, case: Uuid) -> Value {
    let path = format!("/api/cases/{case}/conversation");
    let (code, data) = fixture.call(studio, Method::GET, &path, None).await;
    assert_eq!(code, StatusCode::OK, "{data}");
    data
}

#[tokio::test]
async fn a_turn_stores_the_reply_and_a_requirement_version_once() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, _) = fixture.create_case(&studio).await;
    let (code, inputs) = upload(&fixture, &studio, case, &["ghi-chu.txt"]).await;
    assert_eq!(code, StatusCode::CREATED);
    let input = id(&inputs[0]);

    let message = json!({"text": "Mở quán cà phê", "attachments": [input]});
    let (code, first) = post_message(&fixture, &studio, case, "lan-1", message.clone()).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{first}");
    let run = id(&first);
    assert_eq!(
        wait_run(&fixture, &studio, case, run).await,
        RunStatus::Succeeded
    );

    let (_, again) = post_message(&fixture, &studio, case, "lan-1", message).await;
    assert_eq!(id(&again), run);
    let (code, _) = post_message(&fixture, &studio, case, "lan-1", json!({"text": "khác"})).await;
    assert_eq!(code, StatusCode::CONFLICT);

    let data = conversation(&fixture, &studio, case).await;
    assert_eq!(data["messages"].as_array().unwrap().len(), 2);
    assert_eq!(data["messages"][0]["attachments"][0]["name"], "ghi-chu.txt");
    assert_eq!(data["messages"][1]["sender"], "intake");
    assert_eq!(data["turn"], Value::Null);
    assert_eq!(data["requirement"]["version"], 1);
    assert_eq!(data["requirement"]["items"][0]["code"], "YC-1");
    assert_eq!(
        data["requirement"]["open_questions"][0],
        "Ngân sách bao nhiêu?"
    );
    let history = fixture
        .workspace(case)
        .join(format!("conversation/{run}/hoi-thoai.md"));
    let history = std::fs::read_to_string(history).unwrap();
    assert!(
        history.contains(&format!("inputs/{input}/ghi-chu.txt")),
        "{history}"
    );

    // The same summary on the next turn does not create another version.
    let next = say(&fixture, &studio, case, "Vẫn vậy").await;
    assert_eq!(
        wait_run(&fixture, &studio, case, next).await,
        RunStatus::Succeeded
    );
    let data = conversation(&fixture, &studio, case).await;
    assert_eq!(data["requirement"]["version"], 1);
}

#[tokio::test]
async fn an_agent_runs_with_the_model_the_owner_picked() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, _) = fixture.create_case(&studio).await;
    let (_, agents) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("/api/cases/{case}/agents"),
            None,
        )
        .await;
    let intake = &agents[0];
    assert_eq!(intake["model"], Value::Null);
    let path = format!("/api/cases/{case}/agents/{}", id(intake));
    let edit = |version: u32, model: &str| json!({"version": version, "engine": "claude", "persona": intake["persona"], "model": model});

    for bad in ["--dangerously-skip-permissions", "a b", "x;y"] {
        let (code, _) = fixture
            .call(&studio, Method::PUT, &path, Some(edit(1, bad)))
            .await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (code, saved) = fixture
        .call(&studio, Method::PUT, &path, Some(edit(1, " sonnet ")))
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["model"], "sonnet");

    let run = say(&fixture, &studio, case, "Mở quán cà phê").await;
    assert_eq!(
        wait_run(&fixture, &studio, case, run).await,
        RunStatus::Succeeded
    );
    let log = fixture.data.parent().unwrap().join("models.log");
    assert_eq!(std::fs::read_to_string(log).unwrap(), "sonnet\n");
    let (_, runs) = fixture
        .call(
            &studio,
            Method::GET,
            &format!("/api/cases/{case}/runs"),
            None,
        )
        .await;
    let ran = runs
        .as_array()
        .unwrap()
        .iter()
        .find(|item| id(item) == run)
        .unwrap();
    assert_eq!(ran["model"], "sonnet");

    // Blank goes back to the engine's own default.
    let (_, reset) = fixture
        .call(&studio, Method::PUT, &path, Some(edit(2, "")))
        .await;
    assert_eq!(reset["model"], Value::Null);

    let (code, models) = fixture
        .call(&studio, Method::GET, "/api/models", None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(models[0]["engine"], "claude");
    assert!(
        models[0]["models"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["id"] == "sonnet")
    );
    assert_eq!(models[1]["engine"], "antigravity");
    assert_eq!(models[1]["models"], json!([]));
}

#[tokio::test]
async fn a_badly_formed_reply_fails_the_turn_and_can_run_again() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, _) = fixture.create_case(&studio).await;

    let run = say(&fixture, &studio, case, "Trả sai mẫu").await;
    assert_eq!(
        wait_run(&fixture, &studio, case, run).await,
        RunStatus::Failed
    );
    let data = conversation(&fixture, &studio, case).await;
    assert_eq!(data["messages"].as_array().unwrap().len(), 1);
    assert_eq!(data["requirement"], Value::Null);
    let problem = data["turn"]["problem"].as_str().unwrap();
    assert!(problem.contains("Bối cảnh"), "{problem}");

    let path = format!("/api/cases/{case}/runs/{run}/resume");
    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header("host", "127.0.0.1:8710")
        .header("authorization", format!("Bearer {}", fixture.key()))
        .header("idempotency-key", "chay-lai")
        .body(Body::empty())
        .unwrap();
    let response = agent_workspace::router(studio.clone())
        .oneshot(request)
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let retry = id(&serde_json::from_slice(&bytes).unwrap());
    assert_eq!(
        wait_run(&fixture, &studio, case, retry).await,
        RunStatus::Succeeded
    );
    let data = conversation(&fixture, &studio, case).await;
    assert_eq!(data["messages"].as_array().unwrap().len(), 2);
    assert_eq!(data["requirement"]["version"], 1);
}

#[tokio::test]
async fn a_pending_turn_locks_the_requirement_until_it_is_stopped() {
    let fixture = Fixture::new();
    let studio = fixture.open(60);
    let (case, _) = fixture.create_case(&studio).await;
    let run = say(&fixture, &studio, case, "Xin đợi").await;

    let (code, _) = post_message(&fixture, &studio, case, "hai", json!({"text": "Nữa"})).await;
    assert_eq!(code, StatusCode::CONFLICT);
    let requirements = format!("/api/cases/{case}/requirements");
    let edit = json!({"base_version": 0, "content": "x"});
    let (code, _) = fixture
        .call(&studio, Method::POST, &requirements, Some(edit))
        .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);

    let cancel = format!("/api/cases/{case}/runs/{run}/cancel");
    fixture.call(&studio, Method::POST, &cancel, None).await;
    assert_eq!(
        wait_run(&fixture, &studio, case, run).await,
        RunStatus::Cancelled
    );
    let next = say(&fixture, &studio, case, "Nói tiếp").await;
    // The history still mentions "đợi" earlier, but only the last message drives the turn.
    assert_eq!(
        wait_run(&fixture, &studio, case, next).await,
        RunStatus::Succeeded
    );
}

#[tokio::test]
async fn the_owner_edits_and_confirms_only_the_latest_version() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, _) = fixture.create_case(&studio).await;
    let run = say(&fixture, &studio, case, "Mở quán").await;
    assert_eq!(
        wait_run(&fixture, &studio, case, run).await,
        RunStatus::Succeeded
    );

    let data = conversation(&fixture, &studio, case).await;
    let content = data["requirement"]["content"].as_str().unwrap().replace(
        "- YC-1: Đặt bàn trước",
        "- YC-1: Đặt bàn trước\n- YC-2: Giao hàng",
    );
    let requirements = format!("/api/cases/{case}/requirements");
    let confirm = |version: u32| format!("{requirements}/{version}/confirm");

    let (code, _) = fixture.call(&studio, Method::POST, &confirm(1), None).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let edit = json!({"base_version": 1, "content": content});
    let (code, _) = fixture
        .call(&studio, Method::POST, &requirements, Some(edit.clone()))
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (code, _) = fixture
        .call(&studio, Method::POST, &requirements, Some(edit))
        .await;
    assert_eq!(code, StatusCode::CONFLICT, "stale base version");
    let (code, _) = fixture.call(&studio, Method::POST, &confirm(1), None).await;
    assert_eq!(code, StatusCode::CONFLICT, "old version");

    let data = conversation(&fixture, &studio, case).await;
    assert_eq!(data["requirement"]["version"], 2);
    assert_eq!(data["requirement"]["author"], "owner");
    assert_eq!(data["confirmed_version"], 1);
    let (code, _) = fixture.call(&studio, Method::POST, &confirm(2), None).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (_, versions) = fixture
        .call(&studio, Method::GET, &requirements, None)
        .await;
    assert_eq!(versions.as_array().unwrap().len(), 2);
    assert_eq!(versions[0]["items"][1]["code"], "YC-2");
}

#[tokio::test]
async fn web_files_are_public_while_the_api_still_needs_the_token() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let dist = tempfile::tempdir().unwrap();
    std::fs::write(dist.path().join("index.html"), "<title>Studio</title>").unwrap();
    let get = async |path: &str| {
        let request = axum::http::Request::builder()
            .uri(path)
            .header("host", "127.0.0.1:8710")
            .body(axum::body::Body::empty())
            .unwrap();
        with_web(router(studio.clone()), dist.path())
            .oneshot(request)
            .await
            .unwrap()
    };

    let page = get("/").await;
    assert_eq!(page.status(), StatusCode::OK);
    assert!(page.headers().contains_key("content-security-policy"));
    assert_eq!(get("/api/cases").await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(get("/api/unknown").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(get("/../secret").await.status(), StatusCode::NOT_FOUND);
}
