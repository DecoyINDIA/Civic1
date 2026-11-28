use axum::{routing::get, Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "civic1-api",
        "pilot_geography": "Bhubaneswar, Odisha",
        "government_affiliation": false
    }))
}

#[tokio::main]
async fn main() {
    let app = Router::new().route("/v1/health", get(health));
    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind failed");
    axum::serve(listener, app).await.expect("server error");
}
