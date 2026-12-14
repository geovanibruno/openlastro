use axum::{
    Json, Router,
    extract::{MatchedPath, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use openlastro_postgres::access::{self, Operation};
use openlastro_postgres::{destination::Destinations, systems};
use postgres::{Config, NoTls};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Clone)]
struct App {
    db: Config,
    targets: Arc<Destinations>,
    slots: Arc<Semaphore>,
}

async fn api(
    State(app): State<App>,
    path: MatchedPath,
    headers: HeaderMap,
    uri: axum::http::Uri,
    method: axum::http::Method,
    body: axum::body::Bytes,
) -> (StatusCode, [(&'static str, &'static str); 1], Json<Value>) {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("")
        .to_owned();
    let request = Arc::new(std::sync::OnceLock::<String>::new());
    let correlation = request.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = app
            .slots
            .try_acquire()
            .map_err(|_| access::Error::Storage)?;
        let mut db = app.db.connect(NoTls)?;
        access::verify_runtime(&mut db)?;
        let _ = correlation.set(openlastro_postgres::access::start_request(&mut db)?);
        let op = match path.as_str() {
            "/ready" => {
                return Ok(json!({"ready":true}));
            }
            "/api/v1/me/rotate" => Operation::Rotate,
            "/api/v1/me/revoke" => Operation::Revoke,
            _ => Operation::Discover,
        };
        let res = access::execute(&mut db, &token, op)?;
        if method == axum::http::Method::POST
            && matches!(
                path.as_str().rsplit('/').next(),
                Some("batch" | "query" | "history" | "grants" | "clients")
            )
        {
            let data: Value = serde_json::from_slice(&body).map_err(|_| access::Error::Invalid)?;
            if path.as_str() == "/api/v1/clients" {
                return systems::client(
                    &mut db,
                    &res.identity,
                    data["name"].as_str().ok_or(access::Error::Invalid)?,
                );
            }
            let parts: Vec<_> = uri.path().split('/').collect();
            if parts[5] == "grants" {
                return systems::grant(&mut db, &res.identity, parts[4], &data);
            }
            return openlastro_postgres::records::execute(
                &mut db,
                &app.targets,
                &res.identity,
                parts[4],
                parts[5],
                &data,
            );
        }
        if path.as_str() == "/api/v1/systems" && method == axum::http::Method::POST {
            let data: Value = serde_json::from_slice(&body).map_err(|_| access::Error::Invalid)?;
            if data.as_object().map(|m| m.len()) != Some(3) || data["grant_self"] != "manage_system"
            {
                return Err(access::Error::Invalid);
            }
            let created = systems::register(
                &mut db,
                &app.targets,
                &res.identity,
                data["name"].as_str().ok_or(access::Error::Invalid)?,
                data["destination"].as_str().ok_or(access::Error::Invalid)?,
            )?;
            return Ok(json!({"id":created.id,"name":created.name}));
        }
        if path.as_str().ends_with("/schema") || path.as_str().ends_with("/export") {
            let system = uri.path().split('/').nth(4).ok_or(access::Error::Invalid)?;
            return openlastro_postgres::export::describe(
                &mut db,
                &res.identity,
                system,
                path.as_str().ends_with("/export"),
            );
        }
        if path.as_str().ends_with("/apply") {
            let parts: Vec<_> = uri.path().split('/').collect();
            return openlastro_postgres::apply::apply(
                &mut db,
                &app.targets,
                &res.identity,
                parts[4],
                parts[7],
            );
        }
        if path.as_str().ends_with("/schema/plans") {
            let system = uri.path().split('/').nth(4).ok_or(access::Error::Invalid)?;
            return openlastro_postgres::plans::plan(&mut db, &res.identity, system, &body);
        }
        if path.as_str().starts_with("/api/v1/systems") {
            let filter = uri.path().strip_prefix("/api/v1/systems/");
            let items: Vec<_> = systems::visible(&mut db, &res.identity, filter)?
                .into_iter()
                .map(|s| json!({"id":s.id,"name":s.name}))
                .collect();
            return Ok(if filter.is_some() {
                items[0].clone()
            } else {
                json!({"systems":items})
            });
        }
        Ok(match path.as_str() {
            "/api/v1/me/rotate" => json!({"token":res.replacement}),
            "/api/v1/me/revoke" => json!({"revoked":true}),
            "/api/v1/me/capabilities" => json!({"grants":res.identity.grants}),
            _ => json!({"client_id":res.identity.client,"credential_id":res.identity.credential}),
        })
    })
    .await;
    let (status, body) = match result {
        Ok(Ok(body)) => (StatusCode::OK, body),
        Ok(Err(access::Error::Denied)) => {
            (StatusCode::UNAUTHORIZED, json!({"error":"unauthorized"}))
        }
        Ok(Err(access::Error::Hidden)) => (StatusCode::NOT_FOUND, json!({"error":"not_found"})),
        Ok(Err(access::Error::Invalid)) => {
            (StatusCode::BAD_REQUEST, json!({"error":"invalid_input"}))
        }
        Ok(Err(access::Error::Conflict)) => (StatusCode::CONFLICT, json!({"error":"conflict"})),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error":"unavailable"}),
        ),
    };
    let mut body = body;
    if !status.is_success()
        && let Some(id) = request.get()
    {
        body["request_id"] = json!(id);
    }
    (status, [("cache-control", "no-store")], Json(body))
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    let mut db = std::env::var("OL_RUNTIME_URL")
        .map_err(|_| "Missing OL_RUNTIME_URL")?
        .parse::<Config>()
        .map_err(|_| "Invalid database configuration")?;
    if !matches!(db.get_hosts(),[postgres::config::Host::Tcp(host)] if host=="127.0.0.1" || host=="::1")
        || !db.get_hostaddrs().is_empty()
    {
        return Err("Local database required");
    }
    db.connect_timeout(std::time::Duration::from_secs(3));
    let targets = Destinations::new(std::env::vars().filter_map(|(k, v)| {
        k.strip_prefix("OL_DEST_")
            .map(|name| (name.to_ascii_lowercase(), v))
    }))
    .map_err(|_| "Invalid destination")?;
    let targets = targets
        .with_runtime(std::env::vars().filter_map(|(k, v)| {
            k.strip_prefix("OL_DATA_")
                .map(|name| (name.to_ascii_lowercase(), v))
        }))
        .map_err(|_| "Invalid data role")?;
    let router = Router::new()
        .route("/health", get(|| async { Json(json!({"ok":true})) }))
        .route("/ready", get(api))
        .route("/api/v1/me", get(api))
        .route("/api/v1/me/capabilities", get(api))
        .route("/api/v1/me/rotate", post(api))
        .route("/api/v1/me/revoke", post(api))
        .route("/api/v1/systems", get(api).post(api))
        .route("/api/v1/systems/{id}", get(api))
        .route("/api/v1/systems/{id}/schema/plans", post(api))
        .route("/api/v1/systems/{id}/schema/plans/{plan}/apply", post(api))
        .route("/api/v1/clients", post(api))
        .route("/api/v1/systems/{id}/grants", post(api))
        .route("/api/v1/systems/{id}/batch", post(api))
        .route("/api/v1/systems/{id}/query", post(api))
        .route("/api/v1/systems/{id}/history", post(api))
        .route("/api/v1/systems/{id}/schema", get(api))
        .route("/api/v1/systems/{id}/schema/export", get(api))
        .route(
            "/openapi.json",
            get(|| async {
                Json(
                    serde_json::from_str::<Value>(include_str!("../../../docs/openapi.json"))
                        .expect("embedded specification"),
                )
            }),
        )
        .with_state(App {
            targets: Arc::new(targets),
            db,
            slots: Arc::new(Semaphore::new(8)),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8787")
        .await
        .map_err(|_| "Bind failed")?;
    axum::serve(listener, router)
        .await
        .map_err(|_| "Server failed")
}
