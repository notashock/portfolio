use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, Request, State, rejection::JsonRejection},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use mongodb::bson::{self, Document, oid::ObjectId};
use portfolio_shared::{ChatAnswer, ChatRequest, ChatResponse, Entry, MAX_PROMPT_CHARS};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::{
    chat::{self, Limiter},
    config::Config,
    store::{Collection, Store},
};

const QUESTIONS_PER_MINUTE: u32 = 20;

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

struct Inner {
    config: Config,
    store: Store,
    http: reqwest::Client,
    limiter: Limiter,
}

impl AppState {
    pub fn new(config: Config, store: Store) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(40))
            .build()
            .expect("the HTTP client has valid settings");
        AppState(Arc::new(Inner { config, store, http, limiter: Limiter::new(QUESTIONS_PER_MINUTE) }))
    }
}

pub fn app(state: AppState) -> Router {
    let origins: Vec<HeaderValue> =
        state.0.config.allowed_origins.iter().filter_map(|o| o.parse().ok()).collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE]);

    let writes = Router::new()
        .route("/{collection}", post(create))
        .route("/{collection}/{id}", put(update).delete(remove))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_admin));

    Router::new()
        .route("/", get(|| async { "API is running..." }))
        .route("/health", get(|| async { "ok" }))
        .route("/mcp", post(ask))
        .route("/mcp/", post(ask))
        .route("/{collection}", get(list))
        .route("/{collection}/{id}", get(detail))
        .merge(writes)
        .layer(TimeoutLayer::with_status_code(StatusCode::GATEWAY_TIMEOUT, Duration::from_secs(45)))
        .layer(RequestBodyLimitLayer::new(64 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[derive(Debug)]
pub struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "message": self.1 }))).into_response()
    }
}

impl From<mongodb::error::Error> for ApiError {
    fn from(e: mongodb::error::Error) -> Self {
        // Driver errors can name hosts, so they go to the log and not to the visitor.
        tracing::error!("database: {e}");
        ApiError(StatusCode::SERVICE_UNAVAILABLE, "The database is not reachable right now".into())
    }
}

type ApiResult<T> = Result<T, ApiError>;

fn not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "Not found".into())
}

fn bad_request(message: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, message.into())
}

fn collection(slug: &str) -> ApiResult<Collection> {
    match slug {
        "projects" => Ok(Collection::Projects),
        "skills" => Ok(Collection::Skills),
        "experience" => Ok(Collection::Experiences),
        "certificates" => Ok(Collection::Certifications),
        _ => Err(not_found()),
    }
}

fn object_id(id: &str) -> ApiResult<ObjectId> {
    ObjectId::parse_str(id).map_err(|_| not_found())
}

async fn require_admin(State(state): State<AppState>, request: Request, next: Next) -> ApiResult<Response> {
    let sent = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    match &state.0.config.admin_token {
        Some(token) if bool::from(sent.as_bytes().ct_eq(token.as_bytes())) => Ok(next.run(request).await),
        _ => Err(ApiError(StatusCode::UNAUTHORIZED, "Changing content needs the admin token".into())),
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Certificate {
    #[serde(rename = "_id", skip_serializing_if = "String::is_empty")]
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    issuer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    expiry: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<String>,
}

/// Shapes a stored document for the site. A document that can't be read is
/// logged and skipped, so one bad record can't take a whole page down.
fn present(from: Collection, d: Document) -> Option<Value> {
    let id = d.get_str("_id").unwrap_or("?").to_owned();
    let shaped = match from {
        Collection::Certifications => bson::from_document::<Certificate>(d).map(|c| json!(c)),
        _ => bson::from_document::<Entry>(d).map(|e| json!(e)),
    };
    shaped.inspect_err(|e| tracing::warn!("skipped {from:?} {id}: {e}")).ok()
}

/// Checks a request body and keeps only the known fields.
fn accept(into: Collection, body: Value, creating: bool) -> ApiResult<Document> {
    let invalid = |e: &dyn std::fmt::Display| bad_request(format!("Invalid data: {e}"));
    let (value, required): (Value, &[&str]) = match into {
        Collection::Certifications => (
            json!(serde_json::from_value::<Certificate>(body).map_err(|e| invalid(&e))?),
            &["title", "issuer", "date"],
        ),
        Collection::Experiences => (
            json!(serde_json::from_value::<Entry>(body).map_err(|e| invalid(&e))?),
            &["company", "role", "duration", "contributions"],
        ),
        Collection::Projects | Collection::Skills => {
            (json!(serde_json::from_value::<Entry>(body).map_err(|e| invalid(&e))?), &["title"])
        }
    };
    let mut fields = bson::to_document(&value).map_err(|e| invalid(&e))?;
    fields.remove("_id");
    if creating && let Some(missing) = required.iter().find(|f| !fields.contains_key(**f)) {
        return Err(bad_request(format!("Missing field: {missing}")));
    }
    if fields.is_empty() {
        return Err(bad_request("No fields to save"));
    }
    Ok(fields)
}

async fn list(State(s): State<AppState>, Path(slug): Path<String>) -> ApiResult<Json<Vec<Value>>> {
    let from = collection(&slug)?;
    let docs = s.0.store.all(from).await?;
    Ok(Json(docs.into_iter().filter_map(|d| present(from, d)).collect()))
}

async fn detail(
    State(s): State<AppState>,
    Path((slug, id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let from = collection(&slug)?;
    let found = s.0.store.one(from, object_id(&id)?).await?;
    found.and_then(|d| present(from, d)).map(Json).ok_or_else(not_found)
}

async fn create(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    body: Result<Json<Value>, JsonRejection>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let into = collection(&slug)?;
    let Json(body) = body.map_err(|e| bad_request(e.body_text()))?;
    let id = s.0.store.insert(into, accept(into, body, true)?).await?;
    let saved = s.0.store.one(into, id).await?.and_then(|d| present(into, d)).ok_or_else(not_found)?;
    Ok((StatusCode::CREATED, Json(saved)))
}

async fn update(
    State(s): State<AppState>,
    Path((slug, id)): Path<(String, String)>,
    body: Result<Json<Value>, JsonRejection>,
) -> ApiResult<Json<Value>> {
    let on = collection(&slug)?;
    let id = object_id(&id)?;
    let Json(body) = body.map_err(|e| bad_request(e.body_text()))?;
    if !s.0.store.update(on, id, accept(on, body, false)?).await? {
        return Err(not_found());
    }
    s.0.store.one(on, id).await?.and_then(|d| present(on, d)).map(Json).ok_or_else(not_found)
}

async fn remove(
    State(s): State<AppState>,
    Path((slug, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    if s.0.store.delete(collection(&slug)?, object_id(&id)?).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}

fn chat_error(status: StatusCode, message: &str) -> (StatusCode, Json<ChatResponse>) {
    (status, Json(ChatResponse { error: Some(message.into()), ..Default::default() }))
}

async fn ask(
    State(s): State<AppState>,
    body: Result<Json<ChatRequest>, JsonRejection>,
) -> (StatusCode, Json<ChatResponse>) {
    let Ok(Json(request)) = body else {
        return chat_error(StatusCode::BAD_REQUEST, "The request is not a chat question");
    };
    if request.tool != "gemini" || request.action != "chat" {
        return chat_error(StatusCode::BAD_REQUEST, "Unknown tool or action");
    }
    let question = request.params.prompt.trim();
    if question.is_empty() || question.chars().count() > MAX_PROMPT_CHARS {
        return chat_error(StatusCode::BAD_REQUEST, "Ask a question of up to 1,000 characters");
    }
    let Some(key) = &s.0.config.gemini_key else {
        return chat_error(StatusCode::SERVICE_UNAVAILABLE, "The assistant is not set up");
    };
    if !s.0.limiter.allow() {
        return chat_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many questions right now. Try again in a minute",
        );
    }

    let store = &s.0.store;
    let fetched = futures::try_join!(
        store.all(Collection::Projects),
        store.all(Collection::Skills),
        store.all(Collection::Experiences),
    );
    let (projects, skills, experience) = match fetched {
        Ok(f) => f,
        Err(e) => {
            tracing::error!("database: {e}");
            return chat_error(StatusCode::SERVICE_UNAVAILABLE, "The database is not reachable right now");
        }
    };
    let read = |docs: Vec<Document>| docs.into_iter().filter_map(|d| bson::from_document(d).ok()).collect();
    let data = [("projects", read(projects)), ("skills", read(skills)), ("experience", read(experience))];

    match chat::ask(&s.0.http, key, &s.0.config.gemini_model, question, &data).await {
        Ok(response) => (
            StatusCode::OK,
            Json(ChatResponse { success: true, data: Some(ChatAnswer { response }), error: None }),
        ),
        Err(e) => {
            tracing::error!("gemini: {e}");
            chat_error(StatusCode::BAD_GATEWAY, "The assistant could not answer")
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use mongodb::bson::doc;
    use tower::ServiceExt;

    use super::*;

    fn test_app(token: Option<&str>, docs: Vec<(Collection, Document)>) -> Router {
        let config = Config {
            mongo_uri: String::new(),
            port: 0,
            allowed_origins: vec!["https://site.test".into()],
            admin_token: token.map(Into::into),
            gemini_key: None,
            gemini_model: "m".into(),
        };
        app(AppState::new(config, Store::Memory(Arc::new(std::sync::Mutex::new(docs)))))
    }

    async fn send(
        app: &Router,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut r = Request::builder().method(method).uri(path).header("content-type", "application/json");
        if let Some(t) = token {
            r = r.header("authorization", format!("Bearer {t}"));
        }
        let res = app.clone().oneshot(r.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn lists_with_text_ids_and_skips_unreadable_documents() {
        let id = ObjectId::new();
        let app = test_app(
            None,
            vec![
                (Collection::Projects, doc! { "_id": id, "title": "One", "__v": 0 }),
                (Collection::Projects, doc! { "_id": ObjectId::new(), "title": { "odd": 1 } }),
                (Collection::Skills, doc! { "_id": ObjectId::new(), "title": "Rust" }),
            ],
        );
        let (status, body) = send(&app, "GET", "/projects", None, Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(body, json!([{ "_id": id.to_hex(), "title": "One" }]));
        let (status, body) =
            send(&app, "GET", &format!("/projects/{}", id.to_hex()), None, Value::Null).await;
        assert_eq!((status, &body["title"]), (StatusCode::OK, &json!("One")));
    }

    #[tokio::test]
    async fn unknown_paths_and_ids_are_404() {
        let app = test_app(None, vec![]);
        for path in ["/users", "/projects/nope", "/projects/65f000000000000000000000"] {
            assert_eq!(send(&app, "GET", path, None, Value::Null).await.0, 404, "{path}");
        }
    }

    #[tokio::test]
    async fn writes_need_the_token() {
        let body = json!({ "title": "x" });
        for (configured, sent) in
            [(None, None), (None, Some("")), (Some("s3"), None), (Some("s3"), Some("no"))]
        {
            let app = test_app(configured, vec![]);
            for (method, path) in [
                ("POST", "/projects"),
                ("PUT", "/certificates/65f000000000000000000000"),
                ("DELETE", "/certificates/65f000000000000000000000"),
            ] {
                assert_eq!(send(&app, method, path, sent, body.clone()).await.0, 401, "{method} {path}");
            }
        }
    }

    #[tokio::test]
    async fn admin_can_create_update_and_delete() {
        let app = test_app(Some("s3"), vec![]);
        let t = Some("s3");
        assert_eq!(send(&app, "POST", "/projects", t, json!({ "summary": "no title" })).await.0, 400);
        let (status, made) =
            send(&app, "POST", "/projects", t, json!({ "title": "P", "summary": "S", "$where": "x" })).await;
        assert_eq!(status, 201);
        assert!(made.get("$where").is_none());
        let path = format!("/projects/{}", made["_id"].as_str().unwrap());
        let (_, changed) = send(&app, "PUT", &path, t, json!({ "summary": "S2" })).await;
        assert_eq!((&changed["title"], &changed["summary"]), (&json!("P"), &json!("S2")));
        assert_eq!(send(&app, "DELETE", &path, t, Value::Null).await.0, 204);
        assert_eq!(send(&app, "GET", &path, None, Value::Null).await.0, 404);
    }

    #[tokio::test]
    async fn chat_rejects_bad_questions_and_reports_missing_setup() {
        let app = test_app(None, vec![]);
        let long = "a".repeat(MAX_PROMPT_CHARS + 1);
        for prompt in ["  ", &long] {
            assert_eq!(send(&app, "POST", "/mcp/", None, json!(ChatRequest::new(prompt))).await.0, 400);
        }
        let (status, body) = send(&app, "POST", "/mcp", None, json!(ChatRequest::new("hi"))).await;
        assert_eq!((status, &body["success"]), (StatusCode::SERVICE_UNAVAILABLE, &json!(false)));
    }

    #[tokio::test]
    async fn only_listed_origins_get_cors_headers() {
        let app = test_app(None, vec![]);
        for (origin, allowed) in [("https://site.test", true), ("https://evil.test", false)] {
            let r = Request::builder().uri("/projects").header("origin", origin).body(Body::empty()).unwrap();
            let res = app.clone().oneshot(r).await.unwrap();
            assert_eq!(res.headers().contains_key("access-control-allow-origin"), allowed, "{origin}");
        }
    }
}
