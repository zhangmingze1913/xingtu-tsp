mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn reseller_mapping_is_admin_only_and_unique() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let body = json!({"parent_org":"Partner","child_org":"Org-A"});
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/resellers",
        Some(&token),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/resellers",
        Some(&token),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/resellers",
        Some(&token),
        Some(json!({"parent_org":"Org-A","child_org":"Partner"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, listed) =
        common::request(&app, Method::GET, "/api/resellers", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["items"].as_array().expect("items").len(), 1);
    let (status, created) = common::request(
        &app,
        Method::POST,
        "/api/api-keys",
        Some(&token),
        Some(json!({"name":"reseller-key","role":"viewer","org_name":"Org-A"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let key = created["key"].as_str().expect("key");
    let (status, _) = common::request_api_key(&app, Method::GET, "/api/vehicles", key).await;
    assert_eq!(status, StatusCode::OK);
    let (status, usage) = common::request(
        &app,
        Method::GET,
        "/api/usage/reseller/Partner",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{usage}");
    assert!(usage["total_requests"].as_i64().unwrap_or(0) >= 1);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/resellers",
        None,
        Some(json!({"parent_org":"P","child_org":"C"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn reseller_mapping_can_be_deleted() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/resellers",
        Some(&token),
        Some(json!({"parent_org":"Partner","child_org":"Org-A"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = common::request(
        &app,
        Method::DELETE,
        "/api/resellers/Partner/Org-A",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = common::request(
        &app,
        Method::DELETE,
        "/api/resellers/Partner/Org-A",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, audit) = common::request(
        &app,
        Method::GET,
        "/api/audit?action=reseller.remove",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{audit}");
    assert!(!audit["items"].as_array().expect("items").is_empty());
}
