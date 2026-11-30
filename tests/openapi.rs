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

#[tokio::test]
async fn openapi_paths_exist_in_router() {
    let (app, _state) = common::setup().await;
    let (_, spec) = common::request(&app, Method::GET, "/api/openapi.json", None, None).await;
    let paths = spec["paths"].as_object().expect("paths");
    for (path, item) in paths {
        let Some((method, _)) = item.as_object().and_then(|object| object.iter().next()) else {
            continue;
        };
        let method = match method.as_str() {
            "get" => Method::GET,
            "post" => Method::POST,
            "put" => Method::PUT,
            "delete" => Method::DELETE,
            other => panic!("unexpected method {other}"),
        };
        let mut uri = path.clone();
        while let Some(start) = uri.find('{') {
            let Some(end) = uri[start..].find('}') else {
                break;
            };
            uri.replace_range(start..start + end + 1, "x");
        }
        let (status, body) = common::request(&app, method, &uri, None, None).await;
        assert_ne!(
            status,
            StatusCode::NOT_FOUND,
            "OpenAPI path {path} route missing or method mismatch: {body}"
        );
    }
}
