//! OTA job API and device report state machine.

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
pub struct CreateOtaRequest {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Deserialize)]
pub struct ReportOtaRequest {
    pub status: String,
    pub error: Option<String>,
}

fn validate_url(url: &str) -> Result<(), AppError> {
    let url = url.trim();
    if url.len() > 512 || !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(AppError::bad_request("url must be http(s) and <=512 bytes"));
    }
    Ok(())
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    require_vehicle(&state, &user, &id).await?;
    let jobs = state.db.list_ota_jobs(&id).await?;
    Ok(Json(json!({"items": jobs})))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<CreateOtaRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_write()?;
    let vehicle = require_vehicle(&state, &user, &id).await?;
    if payload.version.trim().is_empty() || payload.version.chars().count() > 64 {
        return Err(AppError::bad_request("version must be 1..=64 characters"));
    }
    validate_url(&payload.url)?;
    if payload.sha256.len() != 64 || !payload.sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(AppError::bad_request("sha256 must be 64 hex characters"));
    }
    let job_id = uuid::Uuid::new_v4().to_string();
    state
        .db
        .create_ota_job(
            &job_id,
            &id,
            &vehicle.vehicle.org_name,
            payload.version.trim(),
            payload.url.trim(),
            &payload.sha256.to_ascii_lowercase(),
            &user.username,
        )
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.ota.create",
            &job_id,
            &format!("vehicle={id};version={}", payload.version.trim()),
        )
        .await?;
    let job = state
        .db
        .ota_job(&job_id)
        .await?
        .ok_or_else(|| AppError::not_found("OTA job not found"))?;
    Ok((StatusCode::CREATED, Json(json!(job))))
}

pub async fn report(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, job_id)): Path<(String, String)>,
    Json(payload): Json<ReportOtaRequest>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    require_vehicle(&state, &user, &id).await?;
    let job = state
        .db
        .ota_job(&job_id)
        .await?
        .ok_or_else(|| AppError::not_found("OTA job not found"))?;
    if job.vehicle_id != id {
        return Err(AppError::not_found("OTA job not found"));
    }
    let next = payload.status.as_str();
    let allowed = match job.status.as_str() {
        "pending" => matches!(next, "downloading" | "installed" | "failed"),
        "downloading" => matches!(next, "installed" | "failed"),
        _ => false,
    };
    if !allowed {
        return Err(AppError::conflict("invalid OTA status transition"));
    }
    if next == "failed" && payload.error.as_deref().unwrap_or("").trim().is_empty() {
        return Err(AppError::bad_request(
            "failed OTA requires an error message",
        ));
    }
    if !state
        .db
        .update_ota_status(&job_id, &id, next, payload.error.as_deref())
        .await?
    {
        return Err(AppError::conflict("OTA job state changed"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.ota.report",
            &job_id,
            &format!("status={next}"),
        )
        .await?;
    let job = state
        .db
        .ota_job(&job_id)
        .await?
        .ok_or_else(|| AppError::not_found("OTA job not found"))?;
    Ok(Json(json!(job)))
}
