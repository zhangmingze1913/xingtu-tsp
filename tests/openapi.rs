mod common;

use axum::http::{Method, StatusCode};

#[tokio::test]
async fn openapi_contract_is_served() {
    let (app, _state) = common::setup().await;
    let (status, body) = common::request(&app, Method::GET, "/api/openapi.json", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["openapi"], "3.1.0");
    assert!(body["paths"]["/api-keys"].is_object());
    assert!(body["paths"]["/webhooks/{id}/test"].is_object());
}
