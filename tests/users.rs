mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn admin_can_manage_iam_users() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, listed) =
        common::request(&app, Method::GET, "/api/users", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["items"].as_array().expect("items").len(), 1);

    let (status, created) = common::request(
        &app,
        Method::POST,
        "/api/users",
        Some(&admin),
        Some(json!({
            "username": "ops",
            "password": "ops12345",
            "display_name": "Ops",
            "role": "viewer",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["id"].as_str().expect("id").to_string();

    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/users",
        Some(&admin),
        Some(json!({
            "username": "ops",
            "password": "ops12345",
            "display_name": "Ops",
            "role": "viewer",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, login) = common::request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "ops", "password": "ops12345"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{login}");
    let ops = login["token"].as_str().expect("token");
    let (status, _) = common::request(&app, Method::GET, "/api/users", Some(ops), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let (status, updated) = common::request(
        &app,
        Method::PATCH,
        &format!("/api/users/{id}"),
        Some(&admin),
        Some(json!({
            "display_name": "Ops Lead",
            "role": "operator",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["role"], "operator");

    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/users/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "ops", "password": "ops12345"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_cannot_delete_self() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let (_, me) = common::request(&app, Method::GET, "/api/auth/me", Some(&admin), None).await;
    let id = me["id"].as_str().expect("id");
    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/users/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn admin_reset_password_revokes_old_session() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, created) = common::request(
        &app,
        Method::POST,
        "/api/users",
        Some(&admin),
        Some(json!({
            "username": "resetme",
            "password": "oldpass123",
            "display_name": "Reset",
            "role": "viewer",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["id"].as_str().expect("id").to_string();
    let (status, login) = common::request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "resetme", "password": "oldpass123"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{login}");
    let old = login["token"].as_str().expect("token").to_string();

    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let (status, reset) = common::request(
        &app,
        Method::PUT,
        &format!("/api/users/{id}/password"),
        Some(&admin),
        Some(json!({"password": "newpass123"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reset}");

    let (status, _) = common::request(&app, Method::GET, "/api/users", Some(&old), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "resetme", "password": "oldpass123"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = common::request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "resetme", "password": "newpass123"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
