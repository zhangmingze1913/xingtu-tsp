mod common;

use axum::http::{Method, StatusCode};

#[tokio::test]
async fn branding_is_public_and_configurable() {
    let (app, _state) = common::setup().await;
    let (status, body) = common::request(&app, Method::GET, "/api/branding", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Test TSP");
    assert_eq!(body["primary_color"], "#22d3ee");
}
