//! Multi-vehicle OTA batch API.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{auth::AuthUser, error::AppError, state::AppState};

use super::vehicles::require_vehicle;

#[derive(Debug, Deserialize)]
pub struct CreateBatchRequest {
    pub vehicle_ids: Vec<String>,
    pub version: String,
    pub url: String,
    pub sha256: String,
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> Result<Json<Value>, AppError> {
    let batches = state.db.list_ota_batches(user.org_filter()).await?;
    Ok(Json(json!({"items": batches})))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateBatchRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_write()?;
    let mut ids = payload.vehicle_ids;
    ids.sort();
    ids.dedup();
    if ids.is_empty() || ids.len() > 100 {
        return Err(AppError::bad_request(
            "vehicle_ids must contain 1..=100 vehicles",
        ));
    }
    if payload.version.trim().is_empty() || payload.version.chars().count() > 64 {
        return Err(AppError::bad_request("version must be 1..=64 characters"));
    }
    if payload.url.len() > 512
        || !(payload.url.starts_with("https://") || payload.url.starts_with("http://"))
    {
        return Err(AppError::bad_request("url must be http(s) and <=512 bytes"));
    }
    if payload.sha256.len() != 64 || !payload.sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(AppError::bad_request("sha256 must be 64 hex characters"));
    }
    let mut org: Option<String> = None;
    for id in &ids {
        let vehicle = require_vehicle(&state, &user, id).await?;
        match &org {
            Some(expected) if expected != &vehicle.vehicle.org_name => {
                return Err(AppError::bad_request(
                    "all vehicles in a batch must belong to the same organization",
                ));
            }
            None => org = Some(vehicle.vehicle.org_name.clone()),
            _ => {}
        }
    }
    let org = org.expect("non-empty vehicle ids");
    let batch_id = uuid::Uuid::new_v4().to_string();
    state
        .db
        .create_ota_batch(
            &batch_id,
            &org,
            payload.version.trim(),
            payload.url.trim(),
            &payload.sha256.to_ascii_lowercase(),
            &user.username,
        )
        .await?;
    for vehicle_id in &ids {
        let job_id = uuid::Uuid::new_v4().to_string();
        state
            .db
            .create_ota_job(
                &job_id,
                vehicle_id,
                &org,
                payload.version.trim(),
                payload.url.trim(),
                &payload.sha256.to_ascii_lowercase(),
                &user.username,
            )
            .await?;
        state
            .db
            .add_ota_batch_item(&batch_id, vehicle_id, &job_id)
            .await?;
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.create",
            &batch_id,
            &format!("vehicles={}", ids.len()),
        )
        .await?;
    let batch = state
        .db
        .ota_batch(&batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"batch": batch, "vehicle_ids": ids})),
    ))
}

pub async fn get(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let items = state.db.ota_batch_items(&id).await?;
    let mut rows = Vec::new();
    for item in items {
        let job = state.db.ota_job(&item.job_id).await?;
        rows.push(json!({"vehicle_id": item.vehicle_id, "job": job}));
    }
    Ok(Json(json!({"batch": batch, "items": rows})))
}
