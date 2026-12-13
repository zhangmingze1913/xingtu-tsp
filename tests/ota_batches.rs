mod common;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;

async fn create_vehicle(app: &axum::Router, token: &str, vin: &str, plate: &str) -> String {
    let (status, vehicle) = common::request(
        app,
        Method::POST,
        "/api/vehicles",
        Some(token),
        Some(json!({
            "vin": vin,
            "plate_no": plate,
            "model": "BATCH-1",
            "driver_name": "Batch",
            "driver_phone": "13800138016",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    vehicle["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn ota_batch_creates_jobs_for_all_vehicles() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let a = create_vehicle(&app, &admin, "LSVAA2A41NXBATCH1", "BATCH001").await;
    let b = create_vehicle(&app, &admin, "LSVAA2A41NXBATCH2", "BATCH002").await;
    let sha = "b".repeat(64);
    let (status, batch) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": [a, b],
            "version": "2.0.0",
            "url": "https://example.com/batch.bin",
            "sha256": sha
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let id = batch["batch"]["id"].as_str().unwrap();
    assert_eq!(batch["vehicle_ids"].as_array().unwrap().len(), 2);

    let (status, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    let items = detail["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["job"]["status"], "pending");
        assert_eq!(item["job"]["firmware_version"], "2.0.0");
    }

    let (status, listed) =
        common::request(&app, Method::GET, "/api/ota/batches", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);

    let (status, paused) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/pause"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{paused}");
    assert_eq!(paused["paused"], 2);
    let (status, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for item in detail["items"].as_array().unwrap() {
        assert_eq!(item["job"]["status"], "paused");
    }
    let (_, paused_job) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{a}/ota"),
        Some(&admin),
        None,
    )
    .await;
    let paused_job_id = paused_job["items"][0]["id"].as_str().unwrap();
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{a}/ota/{paused_job_id}/report"),
        Some(&admin),
        Some(json!({"status": "installed"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, resumed) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/resume"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{resumed}");
    assert_eq!(resumed["resumed"], 2);
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    for item in detail["items"].as_array().unwrap() {
        assert_eq!(item["job"]["status"], "pending");
    }

    let job_id = detail["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["vehicle_id"] == a)
        .and_then(|item| item["job"]["id"].as_str())
        .unwrap()
        .to_string();
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{a}/ota/{job_id}/report"),
        Some(&admin),
        Some(json!({"status": "failed", "error": "test failure"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, retried) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/retry"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{retried}");
    assert_eq!(retried["retried"], 1);
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    let job_id = detail["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["vehicle_id"] == a)
        .and_then(|item| item["job"]["id"].as_str())
        .unwrap()
        .to_string();
    assert_eq!(
        detail["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["vehicle_id"] == a)
            .unwrap()["job"]["status"],
        "pending"
    );
    let (status, cancelled) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/cancel"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert_eq!(cancelled["cancelled"], 2);

    let (status, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for item in detail["items"].as_array().unwrap() {
        assert_eq!(item["job"]["status"], "cancelled");
    }
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{a}/ota/{job_id}/report"),
        Some(&admin),
        Some(json!({"status": "installed"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/ota/batches/{id}/export"))
                .header(header::AUTHORIZATION, format!("Bearer {admin}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let csv = String::from_utf8(body.to_vec()).unwrap();
    assert!(csv.contains("vehicle_id,firmware_version,status"));
    assert!(csv.contains("2.0.0"));
    assert!(csv.contains("cancelled"));

    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": [],
            "version": "2.0.1",
            "url": "https://example.com/batch.bin",
            "sha256": "c".repeat(64)
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rollback_restores_previous_installed_version() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let a = create_vehicle(&app, &admin, "LSVAA2A41NXROLL01", "ROLL001").await;
    let b = create_vehicle(&app, &admin, "LSVAA2A41NXROLL02", "ROLL002").await;
    let sha = "d".repeat(64);
    let (status, first) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": [a, b],
            "version": "1.0.0",
            "url": "https://example.com/v1.bin",
            "sha256": sha
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let first_id = first["batch"]["id"].as_str().unwrap();
    let (_, first_detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{first_id}"),
        Some(&admin),
        None,
    )
    .await;
    for item in first_detail["items"].as_array().unwrap() {
        let vehicle_id = item["vehicle_id"].as_str().unwrap();
        let job_id = item["job"]["id"].as_str().unwrap();
        let (status, _) = common::request(
            &app,
            Method::POST,
            &format!("/api/vehicles/{vehicle_id}/ota/{job_id}/report"),
            Some(&admin),
            Some(json!({"status": "installed"})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let (status, second) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": [a, b],
            "version": "2.0.0",
            "url": "https://example.com/v2.bin",
            "sha256": "e".repeat(64)
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    let second_id = second["batch"]["id"].as_str().unwrap();
    let (status, rolled) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{second_id}/rollback"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rolled}");
    assert_eq!(rolled["rolled_back"], 2);
    assert_eq!(rolled["skipped"], 0);
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{second_id}"),
        Some(&admin),
        None,
    )
    .await;
    for item in detail["items"].as_array().unwrap() {
        assert_eq!(item["job"]["status"], "pending");
        assert_eq!(item["job"]["firmware_version"], "1.0.0");
    }
}

#[tokio::test]
async fn gray_releases_a_percentage_of_jobs() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let a = create_vehicle(&app, &admin, "LSVAA2A41NXGRAY01", "GRAY001").await;
    let b = create_vehicle(&app, &admin, "LSVAA2A41NXGRAY02", "GRAY002").await;
    let (status, batch) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": [a, b],
            "version": "3.0.0",
            "url": "https://example.com/gray.bin",
            "sha256": "f".repeat(64)
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let id = batch["batch"]["id"].as_str().unwrap();
    let (status, gray) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/gray"),
        Some(&admin),
        Some(json!({"percent": 50})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{gray}");
    assert_eq!(gray["released"], 1);
    assert_eq!(gray["paused"], 1);

    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    let statuses: Vec<&str> = detail["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["job"]["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        statuses.iter().filter(|value| **value == "pending").count(),
        1
    );
    assert_eq!(
        statuses.iter().filter(|value| **value == "paused").count(),
        1
    );

    let (status, resumed) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/resume"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{resumed}");
    assert_eq!(resumed["resumed"], 1);
}

#[tokio::test]
async fn batch_requires_admin_approval_when_requested() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let a = create_vehicle(&app, &admin, "LSVAA2A41NXAPPRO1", "APPR001").await;
    let b = create_vehicle(&app, &admin, "LSVAA2A41NXAPPRO2", "APPR002").await;
    let body = json!({
        "vehicle_ids": [a, b],
        "version": "5.0.0",
        "url": "https://example.com/approval.bin",
        "sha256": "1".repeat(64),
        "require_approval": true
    });
    let (status, batch) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    assert_eq!(batch["batch"]["approval_status"], "pending");
    let id = batch["batch"]["id"].as_str().unwrap();
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    for item in detail["items"].as_array().unwrap() {
        assert_eq!(item["job"]["status"], "paused");
    }
    let job_id = detail["items"][0]["job"]["id"].as_str().unwrap();
    let vehicle_id = detail["items"][0]["vehicle_id"].as_str().unwrap();
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{vehicle_id}/ota/{job_id}/report"),
        Some(&admin),
        Some(json!({"status": "installed"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, approved) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/approve"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(detail["batch"]["approval_status"], "approved");
    for item in detail["items"].as_array().unwrap() {
        assert_eq!(item["job"]["status"], "pending");
    }

    let (status, rejected_batch) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": [a],
            "version": "5.0.1",
            "url": "https://example.com/approval2.bin",
            "sha256": "2".repeat(64),
            "require_approval": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{rejected_batch}");
    let rejected_id = rejected_batch["batch"]["id"].as_str().unwrap();
    let (status, rejected) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{rejected_id}/reject"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rejected}");
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{rejected_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(detail["batch"]["approval_status"], "rejected");
    assert_eq!(detail["items"][0]["job"]["status"], "cancelled");
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{rejected_id}/approve"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn gray_can_release_one_vehicle_model_group() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let mut ids = Vec::new();
    for (index, model) in ["MODEL-A", "MODEL-B"].iter().enumerate() {
        let (status, vehicle) = common::request(
            &app,
            Method::POST,
            "/api/vehicles",
            Some(&admin),
            Some(json!({
                "vin": format!("LSVAA2A41NXMODEL{index}"),
                "plate_no": format!("MODEL00{index}"),
                "model": model,
                "driver_name": "Group",
                "driver_phone": "13800138019",
                "org_name": "Org-A"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{vehicle}");
        ids.push(vehicle["id"].as_str().unwrap().to_string());
    }
    let (status, batch) = common::request(
        &app,
        Method::POST,
        "/api/ota/batches",
        Some(&admin),
        Some(json!({
            "vehicle_ids": ids,
            "version": "6.0.0",
            "url": "https://example.com/model.bin",
            "sha256": "3".repeat(64)
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{batch}");
    let id = batch["batch"]["id"].as_str().unwrap();
    let (status, gray) = common::request(
        &app,
        Method::POST,
        &format!("/api/ota/batches/{id}/gray"),
        Some(&admin),
        Some(json!({"model": "MODEL-A"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{gray}");
    assert_eq!(gray["released"], 1);
    assert_eq!(gray["paused"], 1);
    let (_, detail) = common::request(
        &app,
        Method::GET,
        &format!("/api/ota/batches/{id}"),
        Some(&admin),
        None,
    )
    .await;
    let statuses: Vec<&str> = detail["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["job"]["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        statuses.iter().filter(|value| **value == "pending").count(),
        1
    );
    assert_eq!(
        statuses.iter().filter(|value| **value == "paused").count(),
        1
    );
}
