mod common;

use axum::http::{Method, StatusCode};

#[tokio::test]
async fn api_key_authenticates_service_account() {
    let (app, _state) = common::setup().await;
    let (status, body) =
        common::request_api_key(&app, Method::GET, "/api/vehicles", "test-api-key").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) =
        common::request_api_key(&app, Method::GET, "/api/vehicles", "wrong-key").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = common::request(&app, Method::GET, "/api/vehicles", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_can_create_use_and_revoke_api_key() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, created) = common::request(
        &app,
        Method::POST,
        "/api/api-keys",
        Some(&token),
        Some(serde_json::json!({
            "name": "ci",
            "role": "viewer",
            "org_name": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["id"].as_str().expect("id").to_string();
    let key = created["key"].as_str().expect("key").to_string();
    let (status, audit) = common::request(
        &app,
        Method::GET,
        "/api/audit?action=api_key.create",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    assert!(!audit["items"].as_array().expect("items").is_empty());
    let (quota, _) = common::request(
        &app,
        Method::POST,
        "/api/api-keys",
        Some(&token),
        Some(serde_json::json!({"name":"second","role":"viewer","org_name":""})),
    )
    .await;
    assert_eq!(quota, StatusCode::CONFLICT);
    let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", &key).await;
    assert_eq!(status, StatusCode::OK);
    let (status, usage) = common::request(
        &app,
        Method::GET,
        &format!("/api/api-keys/{id}/usage"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{usage}");
    assert!(usage["items"]
        .as_array()
        .expect("items")
        .iter()
        .any(|row| row["requests"].as_i64().unwrap_or(0) >= 1));
    let (status, org_usage) =
        common::request(&app, Method::GET, "/api/usage/org", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "{org_usage}");
    assert!(org_usage["items"]
        .as_array()
        .expect("items")
        .iter()
        .any(|row| row["requests"].as_i64().unwrap_or(0) >= 1));
    let (status, listed) =
        common::request(&app, Method::GET, "/api/api-keys", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(listed["items"]
        .as_array()
        .expect("items")
        .iter()
        .any(|item| item["id"] == id));
    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/api-keys/{id}"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, audit) = common::request(
        &app,
        Method::GET,
        "/api/audit?action=api_key.revoke",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    assert!(!audit["items"].as_array().expect("items").is_empty());
    let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", &key).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn rotating_api_key_invalidates_old_key() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (_, created) = common::request(
        &app,
        Method::POST,
        "/api/api-keys",
        Some(&token),
        Some(serde_json::json!({"name":"rotate","role":"viewer","org_name":""})),
    )
    .await;
    let id = created["id"].as_str().expect("id").to_string();
    let old_key = created["key"].as_str().expect("key").to_string();
    let (status, rotated) = common::request(
        &app,
        Method::POST,
        &format!("/api/api-keys/{id}/rotate"),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rotated}");
    let new_key = rotated["key"].as_str().expect("new key").to_string();
    assert_ne!(old_key, new_key);
    let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", &old_key).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", &new_key).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn daily_api_key_quota_returns_429() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (_, created) = common::request(
        &app,
        Method::POST,
        "/api/api-keys",
        Some(&token),
        Some(serde_json::json!({"name":"quota","role":"viewer","org_name":""})),
    )
    .await;
    let key = created["key"].as_str().expect("key");
    for _ in 0..2 {
        let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", key).await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", key).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}
