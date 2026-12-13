mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn digital_key_authorizes_only_granted_commands() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, vehicle) = common::request(
        &app,
        Method::POST,
        "/api/vehicles",
        Some(&admin),
        Some(json!({
            "vin": "LSVAA2A41NX910001",
            "plate_no": "沪A91001",
            "model": "KEY-1",
            "color": "white",
            "energy_type": "EV",
            "driver_name": "Owner",
            "driver_phone": "13800138001",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    let id = vehicle["id"].as_str().expect("vehicle id").to_string();

    let (status, sample) = common::request(
        &app,
        Method::POST,
        "/api/telemetry",
        Some(&admin),
        Some(json!({
            "vehicle_id": id,
            "lat": 31.2304,
            "lon": 121.4737,
            "speed": 30.0,
            "heading": 90.0,
            "ignition": true,
            "soc": 60.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{sample}");

    let (status, created) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/keys"),
        Some(&admin),
        Some(json!({
            "subject_type": "driver",
            "subject_name": "Alice",
            "permissions": ["lock", "unlock"],
            "ttl_hours": 2
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let key = created["key"].as_str().expect("key").to_string();
    assert!(key.starts_with("VK-"));

    let (status, listed) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/keys"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["items"].as_array().expect("items").len(), 1);
    assert!(listed["items"][0].get("key").is_none());
    assert_eq!(listed["items"][0]["status"], "active");

    let (status, command) = common::request_with_headers(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/key-commands"),
        &[("x-vehicle-key", &key), ("x-vehicle-nonce", "nonce-lock-1")],
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{command}");
    assert_eq!(command["command"], "lock");

    let (status, _) = common::request_with_headers(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/key-commands"),
        &[("x-vehicle-key", &key), ("x-vehicle-nonce", "nonce-lock-1")],
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = common::request_with_header(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/key-commands"),
        "x-vehicle-key",
        &key,
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = common::request_with_headers(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/key-commands"),
        &[
            ("x-vehicle-key", &key),
            ("x-vehicle-nonce", "nonce-start-1"),
        ],
        Some(json!({"command": "start"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let key_id = created["id"].as_str().expect("key id");
    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/vehicles/{id}/keys/{key_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = common::request_with_header(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/key-commands"),
        "x-vehicle-key",
        &key,
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = common::request_with_header(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/key-commands"),
        "x-vehicle-key",
        "VK-INVALID",
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn key_renew_and_rotate_invalidate_the_old_key() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, vehicle) = common::request(
        &app,
        Method::POST,
        "/api/vehicles",
        Some(&admin),
        Some(json!({
            "vin": "LSVAA2A41NXKEYR01",
            "plate_no": "KEYR001",
            "model": "KEY-R",
            "driver_name": "Owner",
            "driver_phone": "13800138018",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    let vehicle_id = vehicle["id"].as_str().unwrap();
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/telemetry",
        Some(&admin),
        Some(json!({
            "vehicle_id": vehicle_id,
            "lat": 31.2304,
            "lon": 121.4737,
            "speed": 20.0,
            "heading": 90.0,
            "ignition": true,
            "soc": 60.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, created) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{vehicle_id}/keys"),
        Some(&admin),
        Some(json!({
            "subject_type": "driver",
            "subject_name": "Renew",
            "permissions": ["lock", "unlock"],
            "ttl_hours": 1
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let key_id = created["id"].as_str().unwrap();
    let old_key = created["key"].as_str().unwrap();
    let old_until = created["valid_until"].as_str().unwrap().to_string();
    let (status, renewed) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{vehicle_id}/keys/{key_id}/renew"),
        Some(&admin),
        Some(json!({"ttl_hours": 4})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{renewed}");
    let new_until = renewed["valid_until"].as_str().unwrap();
    assert!(new_until > old_until.as_str());

    let (status, rotated) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{vehicle_id}/keys/{key_id}/rotate"),
        Some(&admin),
        Some(json!({"ttl_hours": 2})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rotated}");
    let new_key = rotated["key"].as_str().unwrap();
    assert_ne!(new_key, old_key);
    let (status, listed) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{vehicle_id}/keys"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let items = listed["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(
        items
            .iter()
            .filter(|item| item["status"] == "revoked")
            .count(),
        1
    );
    let (status, _) = common::request_with_headers(
        &app,
        Method::POST,
        &format!("/api/vehicles/{vehicle_id}/key-commands"),
        &[("x-vehicle-key", old_key), ("x-vehicle-nonce", "nonce-old")],
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, command) = common::request_with_headers(
        &app,
        Method::POST,
        &format!("/api/vehicles/{vehicle_id}/key-commands"),
        &[("x-vehicle-key", new_key), ("x-vehicle-nonce", "nonce-new")],
        Some(json!({"command": "lock"})),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{command}");
}
