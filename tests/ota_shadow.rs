mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

async fn create_vehicle(app: &axum::Router, token: &str) -> String {
    let (status, vehicle) = common::request(
        app,
        Method::POST,
        "/api/vehicles",
        Some(token),
        Some(json!({
            "vin": "LSVAA2A41NX920001",
            "plate_no": "沪A92001",
            "model": "OTA-1",
            "color": "white",
            "energy_type": "EV",
            "driver_name": "Owner",
            "driver_phone": "13800138002",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    vehicle["id"].as_str().expect("vehicle id").to_string()
}

#[tokio::test]
async fn shadow_and_ota_lifecycle() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let id = create_vehicle(&app, &admin).await;

    let (status, shadow) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/shadow"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{shadow}");
    assert_eq!(shadow["version"], 0);

    let (status, desired) = common::request(
        &app,
        Method::PUT,
        &format!("/api/vehicles/{id}/shadow/desired"),
        Some(&admin),
        Some(json!({"ac": true, "target_soc": 80})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{desired}");
    assert_eq!(desired["version"], 1);
    assert_eq!(desired["desired"]["target_soc"], 80);

    let (status, reported) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/shadow/reported"),
        Some(&admin),
        Some(json!({"ac": true, "soc": 79})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reported}");
    assert_eq!(reported["version"], 2);
    assert_eq!(reported["desired"]["target_soc"], 80);
    assert_eq!(reported["reported"]["soc"], 79);

    let sha = "a".repeat(64);
    let (status, job) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/ota"),
        Some(&admin),
        Some(json!({
            "version": "1.2.3",
            "url": "https://example.com/fw.bin",
            "sha256": sha
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{job}");
    assert_eq!(job["status"], "pending");
    let job_id = job["id"].as_str().expect("job id").to_string();

    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/ota"),
        Some(&admin),
        Some(json!({
            "version": "1.2.4",
            "url": "https://example.com/fw.bin",
            "sha256": "not-a-sha"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, downloading) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/ota/{job_id}/report"),
        Some(&admin),
        Some(json!({"status": "downloading"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{downloading}");
    assert_eq!(downloading["status"], "downloading");

    let (status, installed) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/ota/{job_id}/report"),
        Some(&admin),
        Some(json!({"status": "installed"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{installed}");
    assert_eq!(installed["status"], "installed");
    assert!(installed["completed_at"].is_string());

    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/ota/{job_id}/report"),
        Some(&admin),
        Some(json!({"status": "failed", "error": "late failure"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, listed) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/ota"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["items"].as_array().expect("items").len(), 1);
}
