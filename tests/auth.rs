mod common;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use serde_json::json;
use xingtu_tsp::auth::hash_password;

use common::{request, setup};
use tower::ServiceExt;

#[tokio::test]
async fn authentication_is_required() {
    let (app, _) = setup().await;
    let (status, body) = request(&app, Method::GET, "/api/vehicles", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "unauthorized");

    let (status, _) = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "admin", "password": "wrong"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn viewer_cannot_write() {
    let (app, state) = setup().await;
    let hash = hash_password("viewer123").expect("hash");
    state
        .db
        .create_user("viewer", &hash, "只读用户", "viewer", "")
        .await
        .expect("viewer");
    let (status, body) = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "viewer", "password": "viewer123"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token = body["token"].as_str().expect("token");
    let (status, body) = request(
        &app,
        Method::POST,
        "/api/vehicles",
        Some(token),
        Some(json!({
            "vin": "LSVAA2A41NX888888",
            "plate_no": "沪A·T8888",
            "model": "只读测试",
            "energy_type": "EV"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "forbidden");
}

#[tokio::test]
async fn rs256_jwks_refresh_rotation_and_logout_revoke_work() {
    let (app, _) = setup().await;
    let (status, jwks) = request(&app, Method::GET, "/.well-known/jwks.json", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(jwks["keys"][0]["alg"], "RS256");
    assert!(jwks["keys"][0]["n"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));

    let (status, body) = request(
        &app,
        Method::POST,
        "/api/auth/login",
        None,
        Some(json!({"username": "admin", "password": "admin123"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let access = body["access_token"].as_str().expect("access").to_string();
    let refresh = body["refresh_token"].as_str().expect("refresh").to_string();

    let (status, refreshed) = request(
        &app,
        Method::POST,
        "/api/auth/refresh",
        None,
        Some(json!({"refresh_token": refresh.clone()})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let rotated = refreshed["refresh_token"]
        .as_str()
        .expect("rotated")
        .to_string();
    assert_ne!(refresh, rotated);

    // Rotation revokes the old refresh token.
    let (status, _) = request(
        &app,
        Method::POST,
        "/api/auth/refresh",
        None,
        Some(json!({"refresh_token": refresh})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = request(
        &app,
        Method::POST,
        "/api/auth/logout",
        Some(&access),
        Some(json!({"refresh_token": rotated.clone()})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(&app, Method::GET, "/api/auth/me", Some(&access), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = request(
        &app,
        Method::POST,
        "/api/auth/refresh",
        None,
        Some(json!({"refresh_token": rotated})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn auth_cookies_are_httponly_and_refresh_without_body_token() {
    let (app, _) = setup().await;
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"username":"admin","password":"admin123"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookies: Vec<String> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap().to_string())
        .collect();
    let refresh = cookies
        .iter()
        .find(|cookie| cookie.starts_with("tsp_refresh="))
        .expect("refresh cookie");
    assert!(refresh.contains("HttpOnly"));
    assert!(refresh.contains("SameSite=Strict"));
    let access = cookies
        .iter()
        .find(|cookie| cookie.starts_with("tsp_access="))
        .expect("access cookie");
    assert!(access.contains("HttpOnly"));
    let csrf = cookies
        .iter()
        .find(|cookie| cookie.starts_with("tsp_csrf="))
        .expect("csrf cookie");
    assert!(!csrf.contains("HttpOnly"));
    let refresh_pair = refresh.split(';').next().unwrap();
    let access_pair = access.split(';').next().unwrap();
    let csrf_pair = csrf.split(';').next().unwrap();
    let csrf_value = csrf_pair.strip_prefix("tsp_csrf=").unwrap();

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/refresh")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, refresh_pair)
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|value| value.to_str().unwrap().starts_with("tsp_access=")));

    let blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/vehicles")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, access_pair)
                .body(Body::from(
                    r#"{"vin":"LSVAA2A41NXCSRF01","plate_no":"CSRF001","model":"CSRF","driver_name":"D","driver_phone":"13800138015","org_name":"Org-A"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::FORBIDDEN);

    let allowed = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/vehicles")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, format!("{access_pair}; {csrf_pair}"))
                .header("x-csrf-token", csrf_value)
                .body(Body::from(
                    r#"{"vin":"LSVAA2A41NXCSRF01","plate_no":"CSRF001","model":"CSRF","driver_name":"D","driver_phone":"13800138015","org_name":"Org-A"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(allowed.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn admin_org_context_scopes_vehicle_lists() {
    let (app, _state) = setup().await;
    let admin = common::login(&app).await;
    for (vin, plate, org) in [
        ("LSVAA2A41NXORG001", "ORG0001", "Org-A"),
        ("LSVAA2A41NXORG002", "ORG0002", "Org-B"),
    ] {
        let (status, body) = request(
            &app,
            Method::POST,
            "/api/vehicles",
            Some(&admin),
            Some(json!({
                "vin": vin,
                "plate_no": plate,
                "model": "ORG-TEST",
                "driver_name": "Org",
                "driver_phone": "13800138020",
                "org_name": org
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    let authorization = format!("Bearer {admin}");
    let (status, body) = common::request_with_headers(
        &app,
        Method::GET,
        "/api/vehicles?page_size=100",
        &[
            ("authorization", &authorization),
            ("x-org-context", "Org-B"),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let items = body["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|item| item["org_name"] == "Org-B"));
}
