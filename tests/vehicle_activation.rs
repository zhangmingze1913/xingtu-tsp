mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;
use xingtu_tsp::auth::hash_password;

async fn login_as(app: &axum::Router, username: &str, password: &str) -> String {
    let (status, body) = common::request(
        app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": username, "password": password})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login failed: {body}");
    body["token"].as_str().expect("token").to_string()
}

#[tokio::test]
async fn vehicle_activation_is_one_time_and_org_scoped() {
    let (app, state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, vehicle) = common::request(
        &app,
        Method::POST,
        "/api/vehicles",
        Some(&admin),
        Some(json!({
            "vin": "LSVAA2A41NX900001",
            "plate_no": "沪A90001",
            "model": "ACT-1",
            "color": "white",
            "energy_type": "EV",
            "driver_name": "Owner",
            "driver_phone": "13800138000",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    let id = vehicle["id"].as_str().expect("vehicle id").to_string();

    let (status, issued) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activation"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{issued}");
    let code = issued["code"].as_str().expect("activation code");
    assert_eq!(issued["status"], "pending");

    let (status, info) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/activation"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{info}");
    assert_eq!(info["status"], "pending");
    assert!(info.get("code").is_none());

    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activate"),
        Some(&admin),
        Some(json!({"code": "TSP-WRONG"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    state
        .db
        .create_user(
            "org-b",
            &hash_password("orgb123").expect("hash"),
            "Org B",
            "operator",
            "Org-B",
        )
        .await
        .expect("user");
    let org_b = login_as(&app, "org-b", "orgb123").await;
    let (status, _) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/activation"),
        Some(&org_b),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, active) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activate"),
        Some(&admin),
        Some(json!({"code": code})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{active}");
    assert_eq!(active["status"], "active");
    assert_eq!(active["activated_by"], "admin");

    let (status, owners) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/owners"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{owners}");
    assert_eq!(owners["items"][0]["username"], "admin");
    assert_eq!(owners["items"][0]["role"], "owner");

    let (status, again) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activate"),
        Some(&admin),
        Some(json!({"code": code})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["status"], "active");

    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activation"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn activation_attempts_are_rate_limited() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, vehicle) = common::request(
        &app,
        Method::POST,
        "/api/vehicles",
        Some(&admin),
        Some(json!({
            "vin": "LSVAA2A41NX940001",
            "plate_no": "RATE001",
            "model": "RATE-1",
            "driver_name": "Owner",
            "driver_phone": "13800138014",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    let id = vehicle["id"].as_str().unwrap().to_string();
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activation"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    for _ in 0..5 {
        let (status, _) = common::request(
            &app,
            Method::POST,
            &format!("/api/vehicles/{id}/activate"),
            Some(&admin),
            Some(json!({"code": "TSP-WRONG"})),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activate"),
        Some(&admin),
        Some(json!({"code": "TSP-WRONG"})),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}
