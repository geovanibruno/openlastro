use axum::{
    Json, Router,
    extract::{MatchedPath, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use openlastro_postgres::access::{self, Operation};
use postgres::{Config, NoTls};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Clone)]
struct App {
    db: Config,
    slots: Arc<Semaphore>,
}

async fn api(
    State(app): State<App>,
    path: MatchedPath,
    headers: HeaderMap,
) -> (StatusCode, [(&'static str, &'static str); 1], Json<Value>) {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("")
        .to_owned();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = app
            .slots
            .try_acquire()
            .map_err(|_| access::Error::Storage)?;
        let mut db = app.db.connect(NoTls)?;
        access::verify_runtime(&mut db)?;
        let op = match path.as_str() {
            "/ready" => {
                return Ok(json!({"ready":true}));
            }
            "/api/v1/me/rotate" => Operation::Rotate,
            "/api/v1/me/revoke" => Operation::Revoke,
            _ => Operation::Discover,
        };
        let res = access::execute(&mut db, &token, op)?;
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
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error":"unavailable"}),
        ),
    };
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
    let router = Router::new()
        .route("/health", get(|| async { Json(json!({"ok":true})) }))
        .route("/ready", get(api))
        .route("/api/v1/me", get(api))
        .route("/api/v1/me/capabilities", get(api))
        .route("/api/v1/me/rotate", post(api))
        .route("/api/v1/me/revoke", post(api))
        .with_state(App {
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
