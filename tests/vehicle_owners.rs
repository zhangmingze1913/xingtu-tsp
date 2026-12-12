mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;
use xingtu_tsp::auth::hash_password;

#[tokio::test]
async fn owner_binding_management_and_last_owner_guard() {
    let (app, state) = common::setup().await;
    let admin = common::login(&app).await;
    let (status, vehicle) = common::request(
        &app,
        Method::POST,
        "/api/vehicles",
        Some(&admin),
        Some(json!({
            "vin": "LSVAA2A41NXOWN001",
            "plate_no": "OWNTEST1",
            "model": "OWN-1",
            "driver_name": "Owner",
            "driver_phone": "13800138012",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    let id = vehicle["id"].as_str().unwrap().to_string();

    let (status, issued) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activation"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{issued}");
    let code = issued["code"].as_str().unwrap();
    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/activate"),
        Some(&admin),
        Some(json!({"code": code})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let driver = state
        .db
        .create_user(
            "driver1",
            &hash_password("driver123").expect("hash"),
            "Driver One",
            "viewer",
            "Org-A",
        )
        .await
        .expect("user");
    state
        .db
        .create_user(
            "outsider",
            &hash_password("driver123").expect("hash"),
            "Outsider",
            "viewer",
            "Org-B",
        )
        .await
        .expect("outsider");
    let (status, candidates) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/owner-candidates"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{candidates}");
    let names: Vec<&str> = candidates["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["username"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"driver1"));
    assert!(!names.contains(&"outsider"));

    let (status, owners) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/owners"),
        Some(&admin),
        Some(json!({"user_id": driver.id, "role": "driver"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{owners}");
    assert_eq!(owners["items"].as_array().unwrap().len(), 2);

    let (_, candidates) = common::request(
        &app,
        Method::GET,
        &format!("/api/vehicles/{id}/owner-candidates"),
        Some(&admin),
        None,
    )
    .await;
    let names: Vec<&str> = candidates["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["username"].as_str().unwrap())
        .collect();
    assert!(!names.contains(&"driver1"));

    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/vehicles/{id}/owners/{}", driver.id),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/vehicles/{id}/owners/{}", "missing"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, me) = common::request(&app, Method::GET, "/api/auth/me", Some(&admin), None).await;
    let admin_id = me["id"].as_str().unwrap();
    let (status, _) = common::request(
        &app,
        Method::DELETE,
        &format!("/api/vehicles/{id}/owners/{admin_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let new_owner = state
        .db
        .create_user(
            "newowner",
            &hash_password("newowner123").expect("hash"),
            "New Owner",
            "operator",
            "Org-A",
        )
        .await
        .expect("new owner");
    let (status, transferred) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/owners/{admin_id}/transfer"),
        Some(&admin),
        Some(json!({"to_user_id": new_owner.id})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{transferred}");
    let owners = transferred["items"].as_array().unwrap();
    assert!(owners
        .iter()
        .any(|owner| owner["username"] == "newowner" && owner["role"] == "owner"));
    assert!(!owners.iter().any(|owner| owner["user_id"] == admin_id));

    let (status, _) = common::request(
        &app,
        Method::POST,
        &format!("/api/vehicles/{id}/owners/{admin_id}/transfer"),
        Some(&admin),
        Some(json!({"to_user_id": new_owner.id})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
