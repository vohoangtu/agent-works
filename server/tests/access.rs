mod common;

use agent_workspace::{Studio, router};
use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

async fn call(
    studio: &Studio,
    method: Method,
    path: &str,
    key: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    send(
        router(studio.clone()),
        method,
        path,
        key,
        None,
        body.map(|body| ("application/json", body.to_string())),
    )
    .await
}

fn token(session: &Value) -> String {
    session["token"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn the_owner_signs_in_with_a_password() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let setup_code = fixture.key();
    let cases = async |key: &str| {
        call(&studio, Method::GET, "/api/cases", Some(key), None)
            .await
            .0
    };

    // Before a password exists, the setup code still opens Studio and sets the first one.
    let (code, state) = call(&studio, Method::GET, "/api/auth", None, None).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(state, json!({"password_set": false}));
    assert_eq!(cases(&setup_code).await, StatusCode::OK);
    let (code, problem) = call(
        &studio,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"password": "mat-khau-dai"})),
    )
    .await;
    assert_eq!(code, StatusCode::UNAUTHORIZED, "{problem}");
    for (body, expected) in [
        (
            json!({"setup_code": "sai", "password": "mat-khau-dai"}),
            StatusCode::UNAUTHORIZED,
        ),
        (
            json!({"setup_code": setup_code, "password": "ngan"}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (code, problem) =
            call(&studio, Method::POST, "/api/auth/setup", None, Some(body)).await;
        assert_eq!(code, expected, "{problem}");
    }
    let (code, first) = call(
        &studio,
        Method::POST,
        "/api/auth/setup",
        None,
        Some(json!({"setup_code": setup_code, "password": "mat-khau-dai"})),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{first}");
    let first = token(&first);
    assert_eq!(first.len(), 64);
    assert_eq!(cases(&first).await, StatusCode::OK);
    // From now on the setup code is spent: it neither opens Studio nor sets a password.
    assert_eq!(cases(&setup_code).await, StatusCode::UNAUTHORIZED);
    let (code, _) = call(
        &studio,
        Method::POST,
        "/api/auth/setup",
        None,
        Some(json!({"setup_code": setup_code, "password": "mat-khau-khac"})),
    )
    .await;
    assert_eq!(code, StatusCode::CONFLICT);
    let (_, state) = call(&studio, Method::GET, "/api/auth", None, None).await;
    assert_eq!(state, json!({"password_set": true}));

    // A sign-in from another site is refused before the password is even checked.
    let (code, _) = send(
        router(studio.clone()),
        Method::POST,
        "/api/auth/login",
        None,
        Some("http://example.com"),
        Some((
            "application/json",
            json!({"password": "mat-khau-dai"}).to_string(),
        )),
    )
    .await;
    assert_eq!(code, StatusCode::FORBIDDEN);

    let (code, second) = call(
        &studio,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"password": "mat-khau-dai"})),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{second}");
    let second = token(&second);
    assert_ne!(second, first);
    let (code, _) = call(
        &studio,
        Method::POST,
        "/api/auth/logout",
        Some(&second),
        None,
    )
    .await;
    assert_eq!(code, StatusCode::NO_CONTENT);
    assert_eq!(cases(&second).await, StatusCode::UNAUTHORIZED);
    assert_eq!(cases(&first).await, StatusCode::OK);

    // A new password needs the current one, and signs every other browser out.
    let (code, problem) = call(
        &studio,
        Method::PUT,
        "/api/auth/password",
        Some(&first),
        Some(json!({"current": "sai-mat-khau", "password": "mat-khau-moi"})),
    )
    .await;
    assert_eq!(code, StatusCode::BAD_REQUEST, "{problem}");
    let (code, third) = call(
        &studio,
        Method::PUT,
        "/api/auth/password",
        Some(&first),
        Some(json!({"current": "mat-khau-dai", "password": "mat-khau-moi"})),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{third}");
    let third = token(&third);
    assert_eq!(cases(&first).await, StatusCode::UNAUTHORIZED);
    assert_eq!(cases(&third).await, StatusCode::OK);

    // Sessions outlive a restart; guessing stops after five wrong passwords.
    drop(studio);
    let studio = fixture.open(15);
    let (code, _) = call(&studio, Method::GET, "/api/cases", Some(&third), None).await;
    assert_eq!(code, StatusCode::OK);
    let login = async |password: &str| {
        call(
            &studio,
            Method::POST,
            "/api/auth/login",
            None,
            Some(json!({"password": password})),
        )
        .await
        .0
    };
    for _ in 0..5 {
        assert_eq!(login("doan-mo-thoi").await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(login("mat-khau-moi").await, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn the_owner_changes_the_engine_program_and_time_limit() {
    let fixture = Fixture::new();
    let studio = fixture.open(15);
    let edit = async |studio: &Studio, body: Value| {
        fixture
            .call(studio, Method::PUT, "/api/system", Some(body))
            .await
    };
    let cli = fixture.cli.display().to_string();
    let (_, system) = fixture
        .call(&studio, Method::GET, "/api/system", None)
        .await;
    assert_eq!(system["run_sandbox"], "bubblewrap");
    assert_eq!(system["timeout_seconds"], 15);

    let not_listing = fixture.login.display().to_string();
    let plain = fixture.dir.path().join("ghi-chu.txt");
    std::fs::write(&plain, "không chạy được").unwrap();
    for body in [
        json!({"agent_ctl": cli, "timeout_seconds": 29}),
        json!({"agent_ctl": cli, "timeout_seconds": 3601}),
        json!({"agent_ctl": "agent-ctl", "timeout_seconds": 60}),
        json!({"agent_ctl": "/khong/co/tep/nay", "timeout_seconds": 60}),
        json!({"agent_ctl": plain.display().to_string(), "timeout_seconds": 60}),
        json!({"agent_ctl": not_listing, "timeout_seconds": 60}),
        json!({"agent_ctl": cli, "timeout_seconds": 60, "sandbox": "host"}),
    ] {
        let (code, problem) = edit(&studio, body.clone()).await;
        assert!(code.is_client_error(), "{body}: {problem}");
    }

    let copy = fixture.dir.path().join("ban-sao-agent-ctl");
    std::fs::copy(&fixture.cli, &copy).unwrap();
    let copy = copy.display().to_string();
    let (code, system) = edit(&studio, json!({"agent_ctl": copy, "timeout_seconds": 90})).await;
    assert_eq!(code, StatusCode::OK, "{system}");
    assert_eq!(system["agent_ctl"], copy);
    assert_eq!(system["timeout_seconds"], 90);
    let (code, claude) = fixture
        .call(&studio, Method::POST, "/api/engines/claude/check", None)
        .await;
    assert_eq!(code, StatusCode::OK, "{claude}");
    assert_eq!(claude["ready"], true, "{claude}");

    // What the owner saved is what Studio uses after a restart.
    drop(studio);
    let studio = fixture.open(15);
    let (_, system) = fixture
        .call(&studio, Method::GET, "/api/system", None)
        .await;
    assert_eq!(system["agent_ctl"], copy);
    assert_eq!(system["timeout_seconds"], 90);
}
