//! Lessons an agent proposes from accepted documents (CN-51).

mod common;

use std::{fs, time::Duration};

use agent_workspace::{RunStatus, Studio, router};
use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use common::*;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

const PREFIX: &str = "Bài học đã được chủ dự án duyệt: ";

async fn post_keyed(
    fixture: &Fixture,
    studio: &Studio,
    path: &str,
    key: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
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

async fn get(fixture: &Fixture, studio: &Studio, path: String) -> Value {
    let (code, data) = fixture.call(studio, Method::GET, &path, None).await;
    assert_eq!(code, StatusCode::OK, "{data}");
    data
}

fn agent_of(agents: &Value, slot: &str) -> Uuid {
    id(agents
        .as_array()
        .unwrap()
        .iter()
        .find(|agent| agent["slot"] == slot)
        .unwrap())
}

/// A case whose analysis and strategy the owner accepted.
async fn accepted_case(fixture: &Fixture, studio: &Studio) -> (Uuid, Value) {
    let (case, agents) = fixture.create_case(studio).await;
    let content = "## Bối cảnh\nQuán cà phê.\n## Mục tiêu\nTăng khách.\n## Danh sách yêu cầu\n\
         - YC-1: Đặt bàn trước\n## Ràng buộc\nKhông có\n## Ngoài phạm vi\nKhông có\n\
         ## Câu hỏi mở\nKhông có";
    let path = format!("/api/cases/{case}/requirements");
    let edit = json!({"base_version": 0, "content": content});
    let (code, saved) = fixture.call(studio, Method::POST, &path, Some(edit)).await;
    assert!(code.is_success(), "{saved}");
    let (code, saved) = fixture
        .call(studio, Method::POST, &format!("{path}/1/confirm"), None)
        .await;
    assert!(code.is_success(), "{saved}");

    // Nothing is accepted yet, so there is nothing to learn from.
    let strategy = agent_of(&agents, "strategy");
    let (code, problem) = propose(fixture, studio, case, strategy, "som").await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");

    let run_path = format!("/api/cases/{case}/workflow/run");
    let (code, run) = post_keyed(fixture, studio, &run_path, "chay", json!({"from": null})).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{run}");
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let now = get(fixture, studio, format!("/api/cases/{case}/progress")).await;
            if now["decidable"] == true {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("tài liệu chờ quyết định");
    let decision = format!("/api/cases/{case}/workflow/decision");
    let (code, problem) = post_keyed(fixture, studio, &decision, "", json!({"accept": true})).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{problem}");
    (case, agents)
}

async fn propose(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    agent: Uuid,
    key: &str,
) -> (StatusCode, Value) {
    let path = format!("/api/cases/{case}/lessons/propose");
    post_keyed(fixture, studio, &path, key, json!({"agent_id": agent})).await
}

/// Runs a lesson run to the end and returns its persona snapshot.
async fn learn(fixture: &Fixture, studio: &Studio, case: Uuid, agent: Uuid, key: &str) -> String {
    learn_run(fixture, studio, case, agent, key).await.0
}

/// Like `learn`, also returning what the run read about lessons the owner turned down.
async fn learn_run(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    agent: Uuid,
    key: &str,
) -> (String, Option<String>) {
    let (code, run) = propose(fixture, studio, case, agent, key).await;
    assert_eq!(code, StatusCode::ACCEPTED, "{run}");
    assert_eq!(run["lessons"], true);
    assert_eq!(
        wait_run(fixture, studio, case, id(&run)).await,
        RunStatus::Succeeded
    );
    let (_, again) = propose(fixture, studio, case, agent, key).await;
    assert_eq!(id(&again), id(&run), "one run per key");
    let profile = fs::read_to_string(
        fixture
            .data
            .join("runs")
            .join(id(&run).to_string())
            .join("profile.json"),
    )
    .unwrap();
    let declined = fs::read_to_string(
        fixture
            .workspace(case)
            .join("conversation")
            .join(id(&run).to_string())
            .join("bai-hoc-khong-dung.md"),
    )
    .ok();
    (profile, declined)
}

async fn lessons(fixture: &Fixture, studio: &Studio, case: Uuid) -> Value {
    get(fixture, studio, format!("/api/cases/{case}/lessons")).await
}

async fn decide(
    fixture: &Fixture,
    studio: &Studio,
    case: Uuid,
    lesson: &Value,
    body: Value,
) -> (StatusCode, Value) {
    let path = format!("/api/cases/{case}/lessons/{}", id(lesson));
    fixture.call(studio, Method::PUT, &path, Some(body)).await
}

async fn waiting(fixture: &Fixture, studio: &Studio, case: Uuid) -> Vec<String> {
    get(fixture, studio, format!("/api/cases/{case}")).await["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn approved_lessons_reach_only_their_agent() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let (case, agents) = accepted_case(&fixture, &studio).await;
    let strategy = agent_of(&agents, "strategy");
    let analysis = agent_of(&agents, "analysis");
    let reviewer = agent_of(&agents, "reviewer");

    // Only the writers of accepted documents have something to learn from.
    let (code, problem) = propose(&fixture, &studio, case, reviewer, "cham").await;
    assert_eq!(code, StatusCode::CONFLICT, "{problem}");
    let state = lessons(&fixture, &studio, case).await;
    let learners = state["agents"].as_array().unwrap();
    let documents = |agent: Uuid| {
        learners
            .iter()
            .find(|learner| learner["agent_id"] == agent.to_string())
            .unwrap()["documents"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(documents(strategy), 1);
    assert_eq!(documents(reviewer), 0);

    let (profile, declined) = learn_run(&fixture, &studio, case, strategy, "hoc-1").await;
    assert!(declined.is_none());
    assert!(!profile.contains(PREFIX), "{profile}");

    // Spaces fold into one line; duplicates and blanks are dropped.
    let state = lessons(&fixture, &studio, case).await;
    let proposed = state["lessons"].as_array().unwrap();
    let mut texts: Vec<&str> = proposed
        .iter()
        .map(|lesson| lesson["text"].as_str().unwrap())
        .collect();
    texts.sort();
    assert_eq!(
        texts,
        [
            "Ghi nguồn cho từng số liệu.",
            "Luôn nêu phương án tối thiểu trước."
        ]
    );
    assert!(proposed.iter().all(|lesson| lesson["status"] == "proposed"));
    assert!(
        waiting(&fixture, &studio, case)
            .await
            .contains(&"lessons".into())
    );
    let first = proposed
        .iter()
        .find(|lesson| lesson["text"] == "Luôn nêu phương án tối thiểu trước.")
        .unwrap()
        .clone();
    let second = proposed
        .iter()
        .find(|lesson| lesson["text"] == "Ghi nguồn cho từng số liệu.")
        .unwrap()
        .clone();

    // The owner approves one in their own words and rejects the other.
    let edited = "Luôn nêu phương án chi phí thấp nhất trước.";
    let (code, approved) = decide(
        &fixture,
        &studio,
        case,
        &first,
        json!({"action": "approve", "text": format!("  {edited}\n")}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{approved}");
    assert_eq!(approved["status"], "approved");
    assert_eq!(approved["text"], edited);
    let (code, _) = decide(&fixture, &studio, case, &first, json!({"action": "reject"})).await;
    assert_eq!(code, StatusCode::CONFLICT);
    let (code, rejected) = decide(
        &fixture,
        &studio,
        case,
        &second,
        json!({"action": "reject"}),
    )
    .await;
    assert_eq!(rejected["status"], "rejected", "{code}");
    assert!(
        !waiting(&fixture, &studio, case)
            .await
            .contains(&"lessons".into())
    );
    let (code, _) = decide(
        &fixture,
        &studio,
        case,
        &first,
        json!({"action": "approve", "text": " "}),
    )
    .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);

    // The next run of that agent carries it; another agent's run does not.
    let (profile, declined) = learn_run(&fixture, &studio, case, strategy, "hoc-2").await;
    // The agent is told what the owner turned down, so it does not offer it again.
    assert!(declined.unwrap().contains("Ghi nguồn cho từng số liệu."));
    assert!(profile.contains(&format!("{PREFIX}{edited}")), "{profile}");
    assert!(!profile.contains("Ghi nguồn"), "{profile}");
    let profile = learn(&fixture, &studio, case, analysis, "hoc-3").await;
    assert!(!profile.contains(PREFIX), "{profile}");

    // Revoked lessons stop loading; a deleted one is gone.
    let (_, revoked) = decide(&fixture, &studio, case, &first, json!({"action": "revoke"})).await;
    assert_eq!(revoked["status"], "revoked");
    let (code, _) = decide(&fixture, &studio, case, &first, json!({"action": "revoke"})).await;
    assert_eq!(code, StatusCode::CONFLICT);
    let profile = learn(&fixture, &studio, case, strategy, "hoc-4").await;
    assert!(!profile.contains(PREFIX), "{profile}");
    let path = format!("/api/cases/{case}/lessons/{}", id(&second));
    let (code, _) = fixture.call(&studio, Method::DELETE, &path, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let (code, _) = fixture.call(&studio, Method::DELETE, &path, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND);

    // An approved lesson copied to the team template comes with every new case.
    let (code, _) = decide(
        &fixture,
        &studio,
        case,
        &first,
        json!({"action": "template"}),
    )
    .await;
    assert_eq!(code, StatusCode::CONFLICT, "only approved lessons");
    decide(
        &fixture,
        &studio,
        case,
        &first,
        json!({"action": "approve"}),
    )
    .await;
    let (code, copied) = decide(
        &fixture,
        &studio,
        case,
        &first,
        json!({"action": "template"}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{copied}");
    assert_eq!(copied["in_template"], true);
    let template = get(&fixture, &studio, "/api/team-template/lessons".into()).await;
    assert_eq!(template.as_array().unwrap().len(), 1);
    assert_eq!(template[0]["slot"], "strategy");
    assert_eq!(template[0]["team"], "tu-van");
    assert_eq!(template[0]["text"], edited);
    // The template of an agent slot still answers on its own path.
    get(&fixture, &studio, "/api/team-template".into()).await;

    let (other, other_agents) = fixture.create_case(&studio).await;
    let inherited = lessons(&fixture, &studio, other).await;
    let inherited = inherited["lessons"].as_array().unwrap();
    assert_eq!(inherited.len(), 1);
    assert_eq!(inherited[0]["status"], "approved");
    assert_eq!(inherited[0]["from_template"], true);
    assert_eq!(
        inherited[0]["agent_id"],
        agent_of(&other_agents, "strategy").to_string()
    );
    // A case of another team does not take the lessons of this one.
    let (code, marketing) = fixture
        .call(
            &studio,
            Method::POST,
            "/api/cases",
            Some(json!({"name": "Chiến dịch", "team": "marketing"})),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{marketing}");
    let marketing = lessons(&fixture, &studio, id(&marketing)).await;
    assert!(marketing["lessons"].as_array().unwrap().is_empty());

    // Copying the inherited lesson back adds nothing new to the template.
    let (code, _) = decide(
        &fixture,
        &studio,
        other,
        &inherited[0],
        json!({"action": "template"}),
    )
    .await;
    assert_eq!(code, StatusCode::OK);
    let again = get(&fixture, &studio, "/api/team-template/lessons".into()).await;
    assert_eq!(again.as_array().unwrap().len(), 1);

    let path = format!("/api/team-template/lessons/{}", id(&template[0]));
    let (code, _) = fixture.call(&studio, Method::DELETE, &path, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    let template = get(&fixture, &studio, "/api/team-template/lessons".into()).await;
    assert!(template.as_array().unwrap().is_empty());

    // A case with lessons can still be deleted.
    let path = format!("/api/cases/{case}");
    let name = get(&fixture, &studio, path.clone()).await["name"].clone();
    let (code, problem) = fixture
        .call(
            &studio,
            Method::DELETE,
            &path,
            Some(json!({ "name": name })),
        )
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{problem}");
}
