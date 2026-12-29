use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Path as AxumPath, State},
    http::{header, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use chrono::Local;
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

use crate::state::{write_file_atomic_async, AppState};

// Route-specific body limits
const LIMIT_CONTROL_BYTES: usize = 1 * 1024 * 1024; // 1 MB
const LIMIT_DATA_BYTES: usize = 50 * 1024 * 1024; // 50 MB

/// Embedded default JSON fallbacks (used only when the file does not exist in DATA_DIR).
/// Runtime user data files (`default*.json`, `calender_sticky.json`) are intentionally
/// not embedded so clean clones build without them and return 404 until the user saves.
fn get_embedded_default_json(filename: &str) -> Option<&'static [u8]> {
    match filename {
        "index.json" => Some(include_bytes!("../../index.json")),
        _ => None,
    }
}

fn attach_no_cache_headers(resp: &mut Response) {
    let headers = resp.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-store, must-revalidate"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(header::EXPIRES, HeaderValue::from_static("0"));
}

fn json_no_cache_bytes(status: StatusCode, bytes: Vec<u8>) -> Response {
    let mut resp = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    attach_no_cache_headers(&mut resp);
    resp
}

fn json_no_cache_value(status: StatusCode, value: Value) -> Response {
    let mut resp = (status, Json(value)).into_response();
    attach_no_cache_headers(&mut resp);
    resp
}

/// Validates and joins a user-requested relative path under `root`, blocking path traversal.
fn safe_resolve_relative_path(root: &Path, raw_rel: &str) -> Option<PathBuf> {
    let decoded = percent_decode_str(raw_rel).decode_utf8().ok()?;
    let trimmed = decoded.trim_start_matches('/');
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('\\') || trimmed.contains(':')
    {
        return None;
    }

    let mut clean_rel = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(seg) => clean_rel.push(seg),
            Component::CurDir => continue,
            // Reject ParentDir (..), RootDir, Prefix
            _ => return None,
        }
    }

    if clean_rel.as_os_str().is_empty() {
        return None;
    }

    Some(root.join(clean_rel))
}

/// Atomic JSON save helper with blocking offload for large payloads.
async fn save_json_file<F>(
    state: Arc<AppState>,
    filename: &'static str,
    payload: Value,
    validator: F,
) -> Response
where
    F: FnOnce(&Value) -> Option<String>,
{
    if let Some(err_msg) = validator(&payload) {
        return json_no_cache_value(
            StatusCode::BAD_REQUEST,
            json!({ "ok": false, "error": err_msg }),
        );
    }

    let json_bytes = match tokio::task::spawn_blocking(move || serde_json::to_vec_pretty(&payload))
        .await
    {
        Ok(Ok(b)) => b,
        Ok(Err(err)) => {
            return json_no_cache_value(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "ok": false, "error": err.to_string() }),
            );
        }
        Err(err) => {
            return json_no_cache_value(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "ok": false, "error": err.to_string() }),
            );
        }
    };

    let size = json_bytes.len();
    let target_file = state.get_data_dir().join(filename);
    if let Err(err) = write_file_atomic_async(&target_file, json_bytes).await {
        return json_no_cache_value(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "ok": false, "error": err.to_string() }),
        );
    }

    let now = Local::now().format("%H:%M:%S");
    println!(
        "[{now}] {filename} saved ({size} bytes) -> {}",
        target_file.display()
    );

    json_no_cache_value(StatusCode::OK, json!({ "ok": true }))
}

// ---------------------------------------------------------------------------
// Validators (1:1 parity with server.js)
// ---------------------------------------------------------------------------

fn validate_none(_d: &Value) -> Option<String> {
    None
}

fn validate_members(d: &Value) -> Option<String> {
    if !d.is_object() || d.get("members").is_none_or(Value::is_null) {
        Some("Invalid data: members field required".to_string())
    } else {
        None
    }
}

fn validate_array(label: &str, d: &Value) -> Option<String> {
    if !d.is_array() {
        Some(format!("Invalid data: Array required for {label}"))
    } else {
        None
    }
}

fn validate_groups_and_items(d: &Value) -> Option<String> {
    if !d.is_object()
        || d.get("groups").is_none_or(Value::is_null)
        || d.get("items").is_none_or(Value::is_null)
    {
        Some("Invalid data: groups and items fields required".to_string())
    } else {
        None
    }
}

fn validate_field(field: &str, d: &Value) -> Option<String> {
    if !d.is_object() || d.get(field).is_none_or(Value::is_null) {
        Some(format!("Invalid data: {field} field required"))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Route handlers
// ---------------------------------------------------------------------------

async fn api_status(State(state): State<Arc<AppState>>) -> Response {
    let current_data_dir = state.get_data_dir();
    let current_data_file = current_data_dir.join("index.json");
    let exists = current_data_file.exists();

    json_no_cache_value(
        StatusCode::OK,
        json!({
            "ok": true,
            "dataDir": current_data_dir.to_string_lossy(),
            "dataFile": current_data_file.to_string_lossy(),
            "dataFileExists": exists,
            "runtime": "rust-tauri-v2"
        }),
    )
}

async fn save_calendar(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_calendar.json", d, validate_members).await
}

async fn save_calendar_sticky(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "calender_sticky.json", d, validate_none).await
}

async fn save_flow(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_flow.json", d, validate_members).await
}

async fn save_flow2(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_flow2.json", d, validate_members).await
}

async fn save_gantt(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default.json", d, |v| validate_array("Gantt", v)).await
}

async fn save_gantt_simple(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_gantt_simple.json", d, |v| {
        validate_field("tasks", v)
    })
    .await
}

async fn save_glist(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_glist.json", d, validate_groups_and_items).await
}

async fn save_list(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_list.json", d, validate_groups_and_items).await
}

async fn save_memo(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_memo.json", d, |v| validate_field("groups", v)).await
}

async fn save_vv(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_vv.json", d, |v| {
        validate_field("moduleData", v)
    })
    .await
}

async fn save_wscrum(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_wscrum.json", d, |v| validate_field("logs", v)).await
}

async fn save_index(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "index.json", d, |v| validate_array("index", v)).await
}

async fn save_wcalendar(State(s): State<Arc<AppState>>, Json(d): Json<Value>) -> Response {
    save_json_file(s, "default_wcalendar.json", d, validate_none).await
}

/// Serves `*.json` files from `DATA_DIR` first, falling back to embedded defaults.
async fn get_json_fallback(
    State(state): State<Arc<AppState>>,
    AxumPath(raw_path): AxumPath<String>,
) -> Response {
    let decoded = match percent_decode_str(&raw_path).decode_utf8() {
        Ok(s) => s.into_owned(),
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };

    if !decoded.ends_with(".json") {
        let mut resp = StatusCode::NOT_FOUND.into_response();
        attach_no_cache_headers(&mut resp);
        return resp;
    }

    let data_dir = state.get_data_dir();
    let Some(candidate) = safe_resolve_relative_path(&data_dir, &raw_path) else {
        let mut resp = StatusCode::FORBIDDEN.into_response();
        attach_no_cache_headers(&mut resp);
        return resp;
    };

    // 1. Prefer file on disk inside DATA_DIR
    if candidate.is_file() {
        match tokio::fs::read(&candidate).await {
            Ok(bytes) => return json_no_cache_bytes(StatusCode::OK, bytes),
            Err(err) => {
                return json_no_cache_value(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "ok": false, "error": err.to_string() }),
                );
            }
        }
    }

    // 2. Fallback to embedded default JSON (top-level only)
    let normalized = decoded.trim_start_matches('/');
    if !normalized.contains('/') {
        if let Some(embedded) = get_embedded_default_json(normalized) {
            return json_no_cache_bytes(StatusCode::OK, embedded.to_vec());
        }
    }

    // 3. Not found (frontend handles 404 by clearing only its own localStorage keys)
    let mut resp = StatusCode::NOT_FOUND.into_response();
    attach_no_cache_headers(&mut resp);
    resp
}

pub fn build_router(state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::OPTIONS])
        .allow_headers(Any);

    let control_routes = Router::new()
        .route("/api/status", get(api_status))
        .layer(DefaultBodyLimit::max(LIMIT_CONTROL_BYTES));

    let data_routes = Router::new()
        // Calendar & Calendar Sticky (POST legacy + PUT /api/* standard)
        .route("/save_calendar", post(save_calendar))
        .route("/api/save-calendar", put(save_calendar))
        .route("/save_calendar_sticky", post(save_calendar_sticky))
        .route("/api/save-calendar-sticky", put(save_calendar_sticky))
        // Flow & Flow2
        .route("/api/save", put(save_flow))
        .route("/api/save-flow2", put(save_flow2))
        // Gantt & Simple Gantt
        .route("/api/save-gantt", put(save_gantt))
        .route("/api/save-gantt-simple", put(save_gantt_simple))
        // Group List & List & Memo
        .route("/api/save-glist", put(save_glist))
        .route("/api/save-list", put(save_list))
        .route("/api/save-memo", put(save_memo))
        // V&V & Weekly Scrum & Index
        .route("/api/save-vv", put(save_vv))
        .route("/api/save-wscrum", put(save_wscrum))
        .route("/api/save-index", put(save_index))
        // W-Calendar (POST legacy + PUT /api/* standard)
        .route("/save_wcalendar", post(save_wcalendar))
        .route("/api/save-wcalendar", put(save_wcalendar))
        .layer(DefaultBodyLimit::max(LIMIT_DATA_BYTES));

    Router::new()
        .merge(control_routes)
        .merge(data_routes)
        // Dynamic JSON loader (DATA_DIR first, then embedded fallback)
        .route("/{*path}", get(get_json_fallback))
        .layer(cors)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn make_temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pmbok_rust_test_{}_{}_{}",
            name,
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn read_json_body(resp: Response) -> Value {
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn status_and_no_cache_headers() {
        let dir = make_temp_dir("status");
        let state = Arc::new(AppState::new(dir.clone()));
        let app = build_router(state);

        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get(header::CACHE_CONTROL)
                .and_then(|v| v.to_str().ok()),
            Some("no-cache, no-store, must-revalidate")
        );
        let body = read_json_body(resp).await;
        assert_eq!(body["ok"], true);
        assert_eq!(body["runtime"], "rust-tauri-v2");
        assert_eq!(body["dataFileExists"], false);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn save_and_read_prioritizes_data_dir_and_returns_404_when_missing() {
        let dir = make_temp_dir("priority");
        let state = Arc::new(AppState::new(dir.clone()));
        let app = build_router(state);

        // Before saving, runtime default.json returns 404 (triggers clean frontend state)
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/default.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);

        // Embedded index.json fallback is served when missing from DATA_DIR
        let idx_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/index.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(idx_resp.status(), StatusCode::OK);

        // Save new Gantt array
        let payload = json!([{ "id": "rust-1", "name": "Rust Migration" }]);
        let save_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/api/save-gantt")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(save_resp.status(), StatusCode::OK);

        // Now DATA_DIR copy is served
        let after_resp = app
            .oneshot(
                Request::builder()
                    .uri("/default.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(after_resp.status(), StatusCode::OK);
        let after = read_json_body(after_resp).await;
        assert_eq!(after[0]["id"], "rust-1");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn validators_and_legacy_routes_work() {
        let dir = make_temp_dir("validators");
        let state = Arc::new(AppState::new(dir.clone()));
        let app = build_router(state);

        // Invalid payload for /api/save-gantt (expects array)
        let bad = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/api/save-gantt")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({"bad": true}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

        // Legacy POST /save_calendar validates members field
        let bad_cal = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/save_calendar")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_cal.status(), StatusCode::BAD_REQUEST);

        let good_cal = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/save_calendar")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({"members": []}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_cal.status(), StatusCode::OK);

        // Unknown json returns 404 (triggers frontend cache reset)
        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/default_nonexistent.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        // Path traversal is blocked
        let traversal = app
            .oneshot(
                Request::builder()
                    .uri("/..%2Fsecret.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(traversal.status(), StatusCode::FORBIDDEN);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
