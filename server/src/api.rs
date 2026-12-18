use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    Studio,
    auth::{ChangePassword, Login, SetupPassword},
    conversation::NewMessage,
    error::{Error, Result},
    inputs::MAX_FILE,
    lessons::{DecideLesson, ProposeLessons},
    model::{DeleteCase, EditCase, EditPersona, NewCase, RestorePersona},
    requirements::EditRequirement,
    system::EditSystem,
    templates::{EditTemplateAgent, SaveWorkflow},
    workflow::{EditWorkflow, Step},
};

pub fn router(studio: Studio) -> Router {
    Router::new()
        .route("/api/cases", get(cases).post(create_case))
        .route(
            "/api/cases/{case}",
            get(case_details).patch(edit_case).delete(delete_case),
        )
        .route(
            "/api/cases/{case}/workflow",
            get(workflow).put(edit_workflow),
        )
        .route(
            "/api/cases/{case}/workflow/template",
            post(save_workflow_template),
        )
        .route("/api/team-template", get(team_templates))
        .route(
            "/api/team-template/{team}/{slot}",
            put(edit_team_template).delete(reset_team_template),
        )
        .route("/api/team-template/lessons", get(template_lessons))
        .route(
            "/api/team-template/lessons/{lesson}",
            delete(delete_template_lesson),
        )
        .route("/api/workflow-templates", get(workflow_templates))
        .route(
            "/api/workflow-templates/{template}",
            delete(delete_workflow_template),
        )
        .route("/api/cases/{case}/agents", get(agents))
        .route(
            "/api/cases/{case}/agents/{agent}",
            get(agent).put(edit_persona),
        )
        .route("/api/cases/{case}/agents/{agent}/versions", get(versions))
        .route(
            "/api/cases/{case}/agents/{agent}/restore",
            post(restore_persona),
        )
        .route(
            "/api/cases/{case}/inputs",
            get(inputs)
                .post(upload)
                .layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route("/api/cases/{case}/inputs/folders", post(attach_folder))
        .route("/api/cases/{case}/inputs/{input}", delete(remove))
        .route("/api/cases/{case}/inputs/{input}/preview", get(preview))
        .route("/api/cases/{case}/runs", get(runs))
        .route("/api/cases/{case}/runs/{run}", get(run))
        .route("/api/cases/{case}/runs/{run}/cancel", post(cancel_run))
        .route("/api/cases/{case}/runs/{run}/resume", post(resume_run))
        .route("/api/cases/{case}/runs/{run}/events", get(run_stream))
        .route("/api/cases/{case}/runs/{run}/logs", get(run_logs))
        .route("/api/cases/{case}/progress", get(progress))
        .route("/api/cases/{case}/workflow/run", post(run_workflow))
        .route("/api/cases/{case}/workflow/revise", post(revise))
        .route("/api/cases/{case}/workflow/decision", post(decide))
        .route("/api/cases/{case}/documents/{step}", get(documents))
        .route("/api/cases/{case}/lessons", get(case_lessons))
        .route("/api/cases/{case}/lessons/propose", post(propose_lessons))
        .route(
            "/api/cases/{case}/lessons/{lesson}",
            put(decide_lesson).delete(delete_lesson),
        )
        .route("/api/cases/{case}/conversation", get(conversation))
        .route("/api/cases/{case}/messages", post(send_message))
        .route(
            "/api/cases/{case}/requirements",
            get(requirements).post(edit_requirement),
        )
        .route(
            "/api/cases/{case}/requirements/{version}/confirm",
            post(confirm_requirement),
        )
        .route("/api/engines", get(engines))
        .route("/api/models", get(models))
        .route("/api/engines/{engine}/check", post(check_engine))
        .route("/api/system", get(system).put(edit_system))
        .route("/api/auth/password", put(change_password))
        .route("/api/auth/logout", post(logout))
        // `route_layer`: the access check guards API routes, not the web files merged later.
        .route_layer(middleware::from_fn_with_state(studio.clone(), access))
        .merge(
            // Signing in needs no session, but still only from Studio's own page.
            Router::new()
                .route("/api/auth", get(auth_state))
                .route("/api/auth/login", post(login))
                .route("/api/auth/setup", post(setup_password))
                .route_layer(middleware::from_fn_with_state(studio.clone(), same_site)),
        )
        .with_state(studio)
}

/// Serialises a response for display with secrets masked (CN-56). Stored
/// files and rows keep their original text; only what the owner sees changes.
fn masked<T: serde::Serialize>(studio: &Studio, value: T) -> Result<Json<serde_json::Value>> {
    let mut value = serde_json::to_value(value)?;
    studio.0.redaction.mask_json(&mut value);
    Ok(Json(value))
}

/// Only Studio's own page, on this machine, may call the API (CN-52).
fn from_studio(studio: &Studio, headers: &header::HeaderMap) -> bool {
    let expected_host = format!("127.0.0.1:{}", studio.0.config.port);
    let origin = format!("http://{expected_host}");
    headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        == Some(&expected_host)
        && headers
            .get(header::ORIGIN)
            .is_none_or(|value| value.to_str().ok() == Some(&origin))
}

fn bearer(headers: &header::HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::to_owned)
}

fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        "no-store".parse().expect("header value"),
    );
    response
}

async fn same_site(State(studio): State<Studio>, request: Request, next: Next) -> Response {
    if !from_studio(&studio, request.headers()) {
        return (StatusCode::FORBIDDEN, "Địa chỉ yêu cầu không hợp lệ.").into_response();
    }
    no_store(next.run(request).await)
}

async fn access(State(studio): State<Studio>, request: Request, next: Next) -> Response {
    if !from_studio(&studio, request.headers()) {
        return (StatusCode::FORBIDDEN, "Địa chỉ yêu cầu không hợp lệ.").into_response();
    }
    let valid = match bearer(request.headers()) {
        Some(key) => studio
            .blocking(move |studio| studio.valid_key(&key))
            .await
            .unwrap_or(false),
        None => false,
    };
    if !valid {
        return (StatusCode::UNAUTHORIZED, "Cần đăng nhập Studio.").into_response();
    }
    no_store(next.run(request).await)
}

async fn auth_state(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    Ok(Json(studio.blocking(|studio| studio.auth_state()).await?))
}

async fn login(
    State(studio): State<Studio>,
    Json(login): Json<Login>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.login(login)).await?,
    ))
}

async fn setup_password(
    State(studio): State<Studio>,
    Json(setup): Json<SetupPassword>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.setup_password(setup))
            .await?,
    ))
}

async fn change_password(
    State(studio): State<Studio>,
    Json(change): Json<ChangePassword>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.change_password(change))
            .await?,
    ))
}

async fn logout(
    State(studio): State<Studio>,
    headers: header::HeaderMap,
) -> Result<impl IntoResponse> {
    let key = bearer(&headers).unwrap_or_default();
    studio.blocking(move |studio| studio.logout(&key)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn edit_system(
    State(studio): State<Studio>,
    Json(edit): Json<EditSystem>,
) -> Result<impl IntoResponse> {
    Ok(Json(studio.edit_system(edit).await?))
}

#[derive(Deserialize)]
struct CaseQuery {
    q: Option<String>,
    #[serde(default)]
    archived: bool,
}

async fn cases(
    State(studio): State<Studio>,
    Query(query): Query<CaseQuery>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.cases(query.q, query.archived))
            .await?,
    ))
}

async fn create_case(
    State(studio): State<Studio>,
    Json(data): Json<NewCase>,
) -> Result<impl IntoResponse> {
    Ok((
        StatusCode::CREATED,
        Json(
            studio
                .blocking(move |studio| studio.create_case(data))
                .await?,
        ),
    ))
}

async fn case_details(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.case(case)).await?,
    ))
}

async fn edit_case(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<EditCase>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.edit_case(case, data))
            .await?,
    ))
}

async fn delete_case(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<DeleteCase>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.delete_case(case, data))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn edit_workflow(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<EditWorkflow>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.edit_workflow(case, data))
            .await?,
    ))
}

async fn workflow(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.workflow(case)).await?,
    ))
}

async fn save_workflow_template(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<SaveWorkflow>,
) -> Result<impl IntoResponse> {
    Ok((
        StatusCode::CREATED,
        Json(
            studio
                .blocking(move |studio| studio.save_workflow_template(case, data))
                .await?,
        ),
    ))
}

async fn workflow_templates(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(|studio| studio.workflow_templates())
            .await?,
    ))
}

async fn delete_workflow_template(
    State(studio): State<Studio>,
    Path(template): Path<Uuid>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.delete_workflow_template(template))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn case_lessons(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
) -> Result<impl IntoResponse> {
    let lessons = studio
        .blocking(move |studio| studio.case_lessons(case))
        .await?;
    masked(&studio, lessons)
}

async fn propose_lessons(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(data): Json<ProposeLessons>,
) -> Result<impl IntoResponse> {
    let key = idempotency_key(&headers)?;
    let run = studio.propose_lessons(case, data, key).await?;
    Ok((StatusCode::ACCEPTED, Json(run)))
}

async fn decide_lesson(
    State(studio): State<Studio>,
    Path((case, lesson)): Path<(Uuid, Uuid)>,
    Json(data): Json<DecideLesson>,
) -> Result<impl IntoResponse> {
    let lesson = studio
        .blocking(move |studio| studio.decide_lesson(case, lesson, data))
        .await?;
    masked(&studio, lesson)
}

async fn delete_lesson(
    State(studio): State<Studio>,
    Path((case, lesson)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.delete_lesson(case, lesson))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn template_lessons(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    let lessons = studio.blocking(|studio| studio.template_lessons()).await?;
    masked(&studio, lessons)
}

async fn delete_template_lesson(
    State(studio): State<Studio>,
    Path(lesson): Path<Uuid>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.delete_template_lesson(lesson))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn team_templates(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(|studio| studio.team_templates()).await?,
    ))
}

async fn edit_team_template(
    State(studio): State<Studio>,
    Path((team, slot)): Path<(String, String)>,
    Json(data): Json<EditTemplateAgent>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.edit_team_template(team, slot, data))
            .await?,
    ))
}

async fn reset_team_template(
    State(studio): State<Studio>,
    Path((team, slot)): Path<(String, String)>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.reset_team_template(team, slot))
            .await?,
    ))
}

async fn agents(State(studio): State<Studio>, Path(case): Path<Uuid>) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.agents(case)).await?,
    ))
}

async fn agent(
    State(studio): State<Studio>,
    Path((case, agent)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.current_agent(case, agent))
            .await?,
    ))
}

async fn edit_persona(
    State(studio): State<Studio>,
    Path((case, agent)): Path<(Uuid, Uuid)>,
    Json(data): Json<EditPersona>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.edit_persona(case, agent, data))
            .await?,
    ))
}

async fn versions(
    State(studio): State<Studio>,
    Path((case, agent)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.agent_versions(case, agent))
            .await?,
    ))
}

async fn restore_persona(
    State(studio): State<Studio>,
    Path((case, agent)): Path<(Uuid, Uuid)>,
    Json(data): Json<RestorePersona>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.restore_persona(case, agent, data))
            .await?,
    ))
}

async fn inputs(State(studio): State<Studio>, Path(case): Path<Uuid>) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.inputs(case)).await?,
    ))
}

async fn upload(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    mut body: Multipart,
) -> Result<impl IntoResponse> {
    let mut files = Vec::new();
    while let Some(file) = body.next_field().await.map_err(multipart_error)? {
        if files.len() == 20 {
            return Err(Error::invalid("Mỗi lần tải lên tối đa 20 tệp."));
        }
        let name = file
            .file_name()
            .filter(|_| file.name() == Some("files"))
            .ok_or_else(|| Error::invalid("Nội dung tải lên phải là tệp trong trường files."))?
            .to_owned();
        let bytes = file.bytes().await.map_err(multipart_error)?;
        if bytes.len() > MAX_FILE {
            return Err(Error::TooLarge);
        }
        files.push((name, bytes));
    }
    Ok((
        StatusCode::CREATED,
        Json(
            studio
                .blocking(move |studio| studio.upload(case, files))
                .await?,
        ),
    ))
}

fn multipart_error(error: axum::extract::multipart::MultipartError) -> Error {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
        Error::TooLarge
    } else {
        Error::invalid("Không đọc được nội dung tải lên.")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderRequest {
    path: String,
}

async fn attach_folder(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<FolderRequest>,
) -> Result<impl IntoResponse> {
    Ok((
        StatusCode::CREATED,
        Json(
            studio
                .blocking(move |studio| studio.attach_folder(case, data.path))
                .await?,
        ),
    ))
}

#[derive(Deserialize)]
struct PreviewQuery {
    file: Option<String>,
}

async fn preview(
    State(studio): State<Studio>,
    Path((case, input)): Path<(Uuid, Uuid)>,
    Query(query): Query<PreviewQuery>,
) -> Result<impl IntoResponse> {
    let text = studio
        .blocking(move |studio| studio.preview(case, input, query.file))
        .await?;
    masked(&studio, json!({ "text": text }))
}

async fn remove(
    State(studio): State<Studio>,
    Path((case, input)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.remove_input(case, input))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn engines(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    Ok(Json(studio.available_engines().await?))
}

async fn models(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    Ok(Json(studio.engine_models().await?))
}

async fn system(State(studio): State<Studio>) -> Result<impl IntoResponse> {
    Ok(Json(studio.system_info().await?))
}

async fn check_engine(
    State(studio): State<Studio>,
    Path(engine): Path<String>,
) -> Result<impl IntoResponse> {
    Ok(Json(studio.check_engine(&engine).await?))
}

async fn runs(State(studio): State<Studio>, Path(case): Path<Uuid>) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.runs(case)).await?,
    ))
}

async fn run(
    State(studio): State<Studio>,
    Path((case, run)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio.blocking(move |studio| studio.run(case, run)).await?,
    ))
}

async fn cancel_run(
    State(studio): State<Studio>,
    Path((case, run)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse> {
    Ok(Json(
        studio
            .blocking(move |studio| studio.cancel_run(case, run))
            .await?,
    ))
}

async fn resume_run(
    State(studio): State<Studio>,
    Path((case, run)): Path<(Uuid, Uuid)>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse> {
    let key = idempotency_key(&headers)?;
    let created = studio.resume_run(case, run, key).await?;
    Ok((StatusCode::ACCEPTED, Json(created)))
}

fn idempotency_key(headers: &axum::http::HeaderMap) -> Result<String> {
    headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .filter(|key| {
            (1..=128).contains(&key.len()) && key.bytes().all(|byte| byte.is_ascii_graphic())
        })
        .map(str::to_owned)
        .ok_or_else(|| Error::invalid("Cần tiêu đề Idempotency-Key từ 1 đến 128 ký tự ASCII."))
}

async fn conversation(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
) -> Result<impl IntoResponse> {
    let conversation = studio
        .blocking(move |studio| studio.conversation(case))
        .await?;
    masked(&studio, conversation)
}

async fn send_message(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(data): Json<NewMessage>,
) -> Result<impl IntoResponse> {
    let key = idempotency_key(&headers)?;
    let run = studio.send_message(case, data, key).await?;
    Ok((StatusCode::ACCEPTED, Json(run)))
}

async fn requirements(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
) -> Result<impl IntoResponse> {
    let requirements = studio
        .blocking(move |studio| studio.requirements(case))
        .await?;
    masked(&studio, requirements)
}

async fn edit_requirement(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<EditRequirement>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.edit_requirement(case, data))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn confirm_requirement(
    State(studio): State<Studio>,
    Path((case, version)): Path<(Uuid, u32)>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.confirm_requirement(case, version))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct LogQuery {
    #[serde(default)]
    after: i64,
}

/// One page of a run's log, for clients that poll instead of holding a stream open.
async fn run_logs(
    State(studio): State<Studio>,
    Path((case, run)): Path<(Uuid, Uuid)>,
    Query(query): Query<LogQuery>,
) -> Result<impl IntoResponse> {
    let (_, logs) = studio
        .blocking(move |studio| studio.run_events(case, run, query.after))
        .await?;
    let more = logs.len() == crate::logs::PAGE_SIZE;
    Ok(Json(json!({ "logs": logs, "more": more })))
}

async fn progress(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
) -> Result<impl IntoResponse> {
    let progress = studio.blocking(move |studio| studio.progress(case)).await?;
    masked(&studio, progress)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunWorkflow {
    from: Option<Step>,
}

async fn run_workflow(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(data): Json<RunWorkflow>,
) -> Result<impl IntoResponse> {
    let key = idempotency_key(&headers)?;
    let run = studio.run_workflow(case, data.from, key).await?;
    Ok((StatusCode::ACCEPTED, Json(run)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Revise {
    step: Step,
    note: String,
}

async fn revise(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(data): Json<Revise>,
) -> Result<impl IntoResponse> {
    let key = idempotency_key(&headers)?;
    let run = studio.revise(case, data.step, data.note, key).await?;
    Ok((StatusCode::ACCEPTED, Json(run)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decide {
    accept: bool,
}

async fn decide(
    State(studio): State<Studio>,
    Path(case): Path<Uuid>,
    Json(data): Json<Decide>,
) -> Result<impl IntoResponse> {
    studio
        .blocking(move |studio| studio.decide(case, data.accept))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn documents(
    State(studio): State<Studio>,
    Path((case, step)): Path<(Uuid, Step)>,
) -> Result<impl IntoResponse> {
    let documents = studio
        .blocking(move |studio| studio.documents(case, step))
        .await?;
    masked(&studio, documents)
}

async fn run_stream(
    State(studio): State<Studio>,
    Path((case, run)): Path<(Uuid, Uuid)>,
    headers: axum::http::HeaderMap,
) -> Result<impl IntoResponse> {
    use axum::response::sse::{Event, KeepAlive, Sse};
    use std::convert::Infallible;

    let mut after = match headers.get("last-event-id") {
        Some(header) => header
            .to_str()
            .ok()
            .and_then(|value| value.parse::<i64>().ok())
            .filter(|value| *value >= 0)
            .ok_or_else(|| Error::invalid("Last-Event-ID không hợp lệ."))?,
        None => 0,
    };
    let mut changes = studio.0.event_changes.subscribe();
    changes.borrow_and_update();
    let first = studio
        .blocking(move |studio| studio.run_events(case, run, after))
        .await?;
    let stream = async_stream::stream! {
        let mut page = first;
        let mut previous = None;
        loop {
            let (state, logs) = page;
            let more = logs.len() == crate::logs::PAGE_SIZE;
            for log in logs {
                after = log.seq;
                let event = Event::default().event("log").id(after.to_string())
                    .json_data(&log).expect("serializable log");
                yield Ok::<_, Infallible>(event);
            }
            let finished = state.status.is_finished();
            if previous.as_ref() != Some(&state) && (!finished || !more) {
                let event = Event::default().event("state").json_data(&state).expect("serializable state");
                yield Ok(event);
                previous = Some(state);
            }
            if finished && !more {
                break;
            }
            if !more && changes.changed().await.is_err() {
                break;
            }
            changes.borrow_and_update();
            match studio.blocking(move |studio| studio.run_events(case, run, after)).await {
                Ok(next) => page = next,
                Err(_) => {
                    yield Ok(Event::default().event("stream_error").data("Không đọc được lượt chạy."));
                    break;
                }
            }
        }
    };
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}
