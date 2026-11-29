mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn branding_is_public_and_configurable() {
    let (app, _state) = common::setup().await;
    let (status, body) = common::request(&app, Method::GET, "/api/branding", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Test TSP");
    assert_eq!(body["primary_color"], "#22d3ee");
}

#[tokio::test]
async fn org_branding_overrides_deployment_default() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, _) = common::request(
        &app,
        Method::PUT,
        "/api/branding/Org-A",
        Some(&token),
        Some(json!({
            "name": "Org A TSP",
            "logo_url": "https://cdn.example/org-a.svg",
            "primary_color": "#112233"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) =
        common::request(&app, Method::GET, "/api/branding?org=Org-A", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Org A TSP");
    assert_eq!(body["primary_color"], "#112233");
    let (_, fallback) =
        common::request(&app, Method::GET, "/api/branding?org=Unknown", None, None).await;
    assert_eq!(fallback["name"], "Test TSP");
}

#[tokio::test]
async fn org_branding_rejects_invalid_color() {
    let (app, _state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, _) = common::request(
        &app,
        Method::PUT,
        "/api/branding/Org-A",
        Some(&token),
        Some(json!({"name": "Org A", "primary_color": "red"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
