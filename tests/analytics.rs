mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use serde_json::json;

fn sample_time(minutes_ago: i64) -> String {
    (Utc::now() - Duration::minutes(minutes_ago)).to_rfc3339()
}

async fn create_vehicle(app: &axum::Router, token: &str, vin: &str, plate: &str) -> String {
    let (status, vehicle) = common::request(
        app,
        Method::POST,
        "/api/vehicles",
        Some(token),
        Some(json!({
            "vin": vin,
            "plate_no": plate,
            "model": "AN-1",
            "color": "white",
            "energy_type": "EV",
            "driver_name": "Owner",
            "driver_phone": "13800138003",
            "org_name": "Org-A"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{vehicle}");
    vehicle["id"].as_str().expect("id").to_string()
}

async fn sample(app: &axum::Router, token: &str, id: &str, ts: &str, odo: f64) {
    let (status, body) = common::request(
        app,
        Method::POST,
        "/api/telemetry",
        Some(token),
        Some(json!({
            "vehicle_id": id,
            "ts": ts,
            "lat": 31.2304,
            "lon": 121.4737,
            "speed": 20.0,
            "heading": 90.0,
            "ignition": true,
            "soc": 60.0,
            "odometer_km": odo
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}

#[tokio::test]
async fn operations_analytics_aggregates_fleet() {
    let (app, _state) = common::setup().await;
    let admin = common::login(&app).await;
    let v1 = create_vehicle(&app, &admin, "LSVAA2A41NX930001", "沪A93001").await;
    let v2 = create_vehicle(&app, &admin, "LSVAA2A41NX930002", "沪A93002").await;
    sample(&app, &admin, &v1, &sample_time(10), 100.0).await;
    sample(&app, &admin, &v1, &sample_time(5), 130.0).await;
    sample(&app, &admin, &v2, &sample_time(1), 50.0).await;

    let (status, analytics) = common::request(
        &app,
        Method::GET,
        "/api/analytics/operations?days=7",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{analytics}");
    assert_eq!(analytics["fleet"]["vehicles"], 2);
    assert_eq!(analytics["fleet"]["reporting_vehicles"], 2);
    assert_eq!(analytics["fleet"]["telemetry_points"], 3);
    assert!((analytics["fleet"]["distance_km"].as_f64().unwrap() - 30.0).abs() < 1e-6);
    assert_eq!(analytics["top_vehicles"].as_array().expect("top").len(), 2);
}
