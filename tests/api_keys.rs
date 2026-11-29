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
