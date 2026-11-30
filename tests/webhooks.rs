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
use xingtu_tsp::{models::Alert, realtime::RealtimeEvent};

#[derive(Clone)]
struct HookState {
    attempts: Arc<AtomicUsize>,
    signatures: Arc<Mutex<Vec<String>>>,
    timestamps: Arc<Mutex<Vec<String>>>,
    bodies: Arc<Mutex<Vec<String>>>,
}

async fn receiver(State(state): State<HookState>, headers: HeaderMap, body: Bytes) -> StatusCode {
    state.attempts.fetch_add(1, Ordering::SeqCst);
    if let Some(signature) = headers.get("x-tsp-signature").and_then(|v| v.to_str().ok()) {
        state.signatures.lock().unwrap().push(signature.to_string());
    }
    if let Some(timestamp) = headers.get("x-tsp-timestamp").and_then(|v| v.to_str().ok()) {
        state.timestamps.lock().unwrap().push(timestamp.to_string());
    }
    state
        .bodies
        .lock()
        .unwrap()
        .push(String::from_utf8_lossy(&body).to_string());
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
    std::env::set_var("TSP_WEBHOOK_ALLOW_PRIVATE", "1");
    let state = HookState {
        attempts: Arc::new(AtomicUsize::new(0)),
        signatures: Arc::new(Mutex::new(Vec::new())),
        timestamps: Arc::new(Mutex::new(Vec::new())),
        bodies: Arc::new(Mutex::new(Vec::new())),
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
    let (first_signature, first_timestamp, first_body) = {
        let signatures = state.signatures.lock().unwrap();
        let timestamps = state.timestamps.lock().unwrap();
        let bodies = state.bodies.lock().unwrap();
        assert_eq!(signatures.len(), 3);
        assert_eq!(timestamps.len(), 3);
        (
            signatures[0].clone(),
            timestamps[0].clone(),
            bodies[0].clone(),
        )
    };
    assert!(first_signature.starts_with("sha256="));
    assert!(first_timestamp.parse::<i64>().is_ok());
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(
        hook["secret"].as_str().expect("secret").as_bytes(),
    )
    .expect("hmac");
    use hmac::Mac as _;
    mac.update(format!("{first_timestamp}.").as_bytes());
    mac.update(first_body.as_bytes());
    let expected = format!(
        "sha256={}",
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    assert_eq!(first_signature, expected);
    let (status, deliveries) = common::request(
        &app,
        Method::GET,
        &format!("/api/webhooks/{id}/deliveries"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{deliveries}");
    assert_eq!(deliveries["items"].as_array().expect("items").len(), 1);
    assert_eq!(deliveries["items"][0]["status"], "delivered");
    assert_eq!(deliveries["items"][0]["attempts"], 3);
    let (status, audit) = common::request(
        &app,
        Method::GET,
        "/api/audit?action=webhook.test",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    assert!(!audit["items"].as_array().expect("items").is_empty());
}

#[derive(Clone)]
struct AlertState {
    events: Arc<Mutex<Vec<(String, String)>>>,
}

async fn alert_receiver(
    State(state): State<AlertState>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let event = headers
        .get("x-tsp-event")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    state
        .events
        .lock()
        .unwrap()
        .push((event, String::from_utf8_lossy(&body).to_string()));
    StatusCode::OK
}

#[tokio::test]
async fn alert_is_delivered_to_webhook() {
    std::env::set_var("TSP_WEBHOOK_ALLOW_PRIVATE", "1");
    let state = AlertState {
        events: Arc::new(Mutex::new(Vec::new())),
    };
    let receiver_app = Router::new()
        .route("/alert", post(alert_receiver))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, receiver_app).await;
    });

    let (app, app_state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, hook) = common::request(
        &app,
        Method::POST,
        "/api/webhooks",
        Some(&token),
        Some(json!({"url": format!("http://{addr}/alert")})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{hook}");
    xingtu_tsp::services::webhook::spawn_alert_dispatcher(app_state.clone());
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    app_state.publish_realtime(RealtimeEvent::Alert {
        alert: Alert {
            id: "alert-test".to_string(),
            vehicle_id: "veh-test".to_string(),
            alert_type: "overspeed".to_string(),
            level: "warning".to_string(),
            title: "Overspeed".to_string(),
            message: "test".to_string(),
            lat: None,
            lon: None,
            ts: "2026-11-30T00:00:00Z".to_string(),
            acknowledged: false,
            ack_by: None,
            ack_at: None,
            plate_no: None,
            model: None,
        },
    });
    for _ in 0..20 {
        if !state.events.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let events = state.events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, "alert");
    assert!(events[0].1.contains("alert-test"));
}

async fn always_fail() -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

#[tokio::test]
async fn failed_delivery_can_be_replayed() {
    std::env::set_var("TSP_WEBHOOK_ALLOW_PRIVATE", "1");
    let receiver_app = Router::new().route("/fail", post(always_fail));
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
        Some(json!({"url": format!("http://{addr}/fail")})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{hook}");
    let id = hook["id"].as_str().expect("id").to_string();
    let (_, result) = common::request(
        &app,
        Method::POST,
        &format!("/api/webhooks/{id}/test"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(result["delivered"], false);
    let (_, deliveries) = common::request(
        &app,
        Method::GET,
        &format!("/api/webhooks/{id}/deliveries"),
        Some(&token),
        None,
    )
    .await;
    let delivery_id = deliveries["items"][0]["id"].as_str().expect("delivery");
    let (status, replay) = common::request(
        &app,
        Method::POST,
        &format!("/api/webhooks/{id}/deliveries/{delivery_id}/replay"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert_eq!(replay["delivered"], false);
    assert_eq!(replay["attempts"], 3);
    let (_, after) = common::request(
        &app,
        Method::GET,
        &format!("/api/webhooks/{id}/deliveries"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(after["items"].as_array().expect("items").len(), 2);
    let (status, audit) = common::request(
        &app,
        Method::GET,
        "/api/audit?action=webhook.replay",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    assert!(!audit["items"].as_array().expect("items").is_empty());
}

#[tokio::test]
async fn webhook_quota_is_enforced_per_org() {
    std::env::set_var("TSP_WEBHOOK_ALLOW_PRIVATE", "1");
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let body = json!({"url": "https://example.com/hook"});
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/webhooks",
        Some(&token),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/webhooks",
        Some(&token),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}
