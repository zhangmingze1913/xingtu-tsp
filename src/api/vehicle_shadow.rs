//! Device shadow API.

use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};

use crate::{auth::AuthUser, error::AppError, state::AppState};

use super::vehicles::require_vehicle;

fn shadow_json(shadow: crate::db::vehicle_shadow::DeviceShadow) -> Value {
    json!({
        "vehicle_id": shadow.vehicle_id,
        "desired": shadow.desired,
        "reported": shadow.reported,
        "version": shadow.version,
        "updated_at": shadow.updated_at,
    })
}

fn empty_shadow(vehicle_id: &str) -> Value {
    json!({
        "vehicle_id": vehicle_id,
        "desired": {},
        "reported": {},
        "version": 0,
        "updated_at": Value::Null,
    })
}

pub async fn get(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    require_vehicle(&state, &user, &id).await?;
    Ok(Json(match state.db.device_shadow(&id).await? {
        Some(shadow) => shadow_json(shadow),
        None => empty_shadow(&id),
    }))
}

pub async fn put_desired(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    require_vehicle(&state, &user, &id).await?;
    if !payload.is_object() {
        return Err(AppError::bad_request("desired must be a JSON object"));
    }
    let existing = state.db.device_shadow(&id).await?;
    let version = existing.as_ref().map(|shadow| shadow.version).unwrap_or(0) + 1;
    let reported = existing
        .map(|shadow| shadow.reported)
        .unwrap_or_else(|| json!({}));
    state
        .db
        .set_device_shadow(&id, &payload, &reported, version)
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.shadow.desired",
            &id,
            &format!("version={version}"),
        )
        .await?;
    Ok(Json(match state.db.device_shadow(&id).await? {
        Some(shadow) => shadow_json(shadow),
        None => empty_shadow(&id),
    }))
}

pub async fn put_reported(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    require_vehicle(&state, &user, &id).await?;
    if !payload.is_object() {
        return Err(AppError::bad_request("reported must be a JSON object"));
    }
    let existing = state.db.device_shadow(&id).await?;
    let version = existing.as_ref().map(|shadow| shadow.version).unwrap_or(0) + 1;
    let desired = existing
        .map(|shadow| shadow.desired)
        .unwrap_or_else(|| json!({}));
    state
        .db
        .set_device_shadow(&id, &desired, &payload, version)
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.shadow.reported",
            &id,
            &format!("version={version}"),
        )
        .await?;
    Ok(Json(match state.db.device_shadow(&id).await? {
        Some(shadow) => shadow_json(shadow),
        None => empty_shadow(&id),
    }))
}
