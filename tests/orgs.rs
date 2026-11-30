mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn org_purge_removes_integration_config() {
    let (app, state) = common::setup().await;
    let token = common::login(&app).await;
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/api-keys",
        Some(&token),
        Some(json!({"name":"org-key","role":"viewer","org_name":"Org-A"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    state
        .db
        .create_webhook("Org-A", "https://example/hook", "secret")
        .await
        .expect("webhook");
    let (status, _) = common::request(
        &app,
        Method::PUT,
        "/api/branding/Org-A",
        Some(&token),
        Some(json!({"name":"Org A","primary_color":"#112233"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/resellers",
        Some(&token),
        Some(json!({"parent_org":"Partner","child_org":"Org-A"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, result) =
        common::request(&app, Method::DELETE, "/api/orgs/Org-A", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["cleanup"]["api_keys"], 1);
    assert_eq!(result["cleanup"]["webhooks"], 1);
    assert_eq!(result["cleanup"]["branding"], 1);
    assert_eq!(result["cleanup"]["resellers"], 1);
    let (_, keys) = common::request(&app, Method::GET, "/api/api-keys", Some(&token), None).await;
    assert!(keys["items"].as_array().expect("items").is_empty());
    let (_, brand) =
        common::request(&app, Method::GET, "/api/branding?org=Org-A", None, None).await;
    assert_eq!(brand["name"], "Test TSP");
}
