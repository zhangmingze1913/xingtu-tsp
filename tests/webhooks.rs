mod common;

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    routing::post,
    Router,
};
use serde_json::json;

#[derive(Clone)]
struct HookState {
    attempts: Arc<AtomicUsize>,
    signatures: Arc<Mutex<Vec<String>>>,
}

async fn receiver(State(state): State<HookState>, headers: HeaderMap, body: Bytes) -> StatusCode {
    state.attempts.fetch_add(1, Ordering::SeqCst);
    if let Some(signature) = headers.get("x-tsp-signature").and_then(|v| v.to_str().ok()) {
        state.signatures.lock().unwrap().push(signature.to_string());
    }
    let payload: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    assert_eq!(payload["event"], "webhook.test");
    if state.attempts.load(Ordering::SeqCst) <= 2 {
        StatusCode::INTERNAL_SERVER_ERROR
    } else {
        StatusCode::OK
    }
}

#[tokio::test]
async fn webhook_test_delivery_is_signed_and_retried() {
    let state = HookState {
        attempts: Arc::new(AtomicUsize::new(0)),
        signatures: Arc::new(Mutex::new(Vec::new())),
    };
    let receiver_app = Router::new()
        .route("/hook", post(receiver))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, receiver_app).await;
    });

    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, hook) = common::request(
        &app,
        Method::POST,
        "/api/webhooks",
        Some(&token),
        Some(json!({"url": format!("http://{addr}/hook")})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{hook}");
    let id = hook["id"].as_str().expect("id");
    assert!(hook["secret"]
        .as_str()
        .expect("secret")
        .starts_with("whsec_"));
    let (status, result) = common::request(
        &app,
        Method::POST,
        &format!("/api/webhooks/{id}/test"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["attempts"], 3);
    assert_eq!(result["delivered"], true);
    assert_eq!(state.attempts.load(Ordering::SeqCst), 3);
    let signatures = state.signatures.lock().unwrap();
    assert_eq!(signatures.len(), 3);
    assert!(signatures[0].starts_with("sha256="));
}
