//! Multi-vehicle OTA batch API.

use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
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
    #[serde(default)]
    pub require_approval: bool,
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
    let (approval_status, job_status) = if payload.require_approval {
        ("pending", "paused")
    } else {
        ("approved", "pending")
    };
    let batch_id = uuid::Uuid::new_v4().to_string();
    state
        .db
        .create_ota_batch_with_jobs(
            &batch_id,
            &org,
            payload.version.trim(),
            payload.url.trim(),
            &payload.sha256.to_ascii_lowercase(),
            &user.username,
            &ids,
            approval_status,
            job_status,
        )
        .await?;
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
    let rows: Vec<Value> = state
        .db
        .ota_batch_jobs(&id)
        .await?
        .into_iter()
        .map(|(vehicle_id, job)| json!({"vehicle_id": vehicle_id, "job": job}))
        .collect();
    Ok(Json(json!({"batch": batch, "items": rows})))
}

pub async fn cancel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let cancelled = state.db.cancel_ota_batch_jobs(&id).await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.cancel",
            &id,
            &format!("cancelled={cancelled}"),
        )
        .await?;
    Ok(Json(json!({"id": id, "cancelled": cancelled})))
}

pub async fn pause(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let paused = state.db.pause_ota_batch_jobs(&id).await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.pause",
            &id,
            &format!("paused={paused}"),
        )
        .await?;
    Ok(Json(json!({"id": id, "paused": paused})))
}

pub async fn resume(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let resumed = state.db.resume_ota_batch_jobs(&id).await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.resume",
            &id,
            &format!("resumed={resumed}"),
        )
        .await?;
    Ok(Json(json!({"id": id, "resumed": resumed})))
}

pub async fn retry(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let retried = state.db.retry_failed_ota_batch_jobs(&id).await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.retry",
            &id,
            &format!("retried={retried}"),
        )
        .await?;
    Ok(Json(json!({"id": id, "retried": retried})))
}

pub async fn rollback(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let (rolled, skipped) = state.db.rollback_ota_batch_jobs(&id).await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.rollback",
            &id,
            &format!("rolled={rolled};skipped={skipped}"),
        )
        .await?;
    Ok(Json(
        json!({"id": id, "rolled_back": rolled, "skipped": skipped}),
    ))
}

#[derive(Debug, serde::Deserialize)]
pub struct GrayRequest {
    pub percent: Option<u8>,
    pub model: Option<String>,
}

pub async fn gray(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<GrayRequest>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let model = payload
        .model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let (released, paused, mode) = if let Some(model) = model {
        let (released, paused) = state.db.gray_ota_batch_jobs_by_model(&id, model).await?;
        (released, paused, json!({"model": model}))
    } else {
        let percent = payload
            .percent
            .filter(|value| (1..=100).contains(value))
            .ok_or_else(|| AppError::bad_request("percent must be 1..=100 or model is required"))?;
        let (released, paused) = state.db.gray_ota_batch_jobs(&id, percent).await?;
        (released, paused, json!({"percent": percent}))
    };
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.gray",
            &id,
            &format!("{mode};released={released};paused={paused}"),
        )
        .await?;
    Ok(Json(json!({
        "id": id,
        "mode": mode,
        "released": released,
        "paused": paused
    })))
}

pub async fn export(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    let rows = state.db.ota_batch_jobs(&id).await?;
    let mut csv =
        String::from("vehicle_id,firmware_version,status,error,created_at,completed_at\n");
    for (vehicle_id, job) in rows {
        let escape = |value: &str| format!("\"{}\"", value.replace('"', "\"\""));
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            escape(&vehicle_id),
            escape(&job.firmware_version),
            escape(&job.status),
            escape(job.error.as_deref().unwrap_or("")),
            escape(&job.created_at),
            escape(job.completed_at.as_deref().unwrap_or("")),
        ));
    }
    Ok((
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/csv; charset=utf-8"),
        )],
        csv,
    )
        .into_response())
}

pub async fn approve(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    if !user.is_admin() {
        return Err(AppError::forbidden("仅管理员可审批批次"));
    }
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    if !state.db.approve_ota_batch(&id).await? {
        return Err(AppError::conflict("批次不在待审批状态"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.approve",
            &id,
            "approved",
        )
        .await?;
    Ok(Json(json!({"id": id, "approval_status": "approved"})))
}

pub async fn reject(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    if !user.is_admin() {
        return Err(AppError::forbidden("仅管理员可审批批次"));
    }
    let batch = state
        .db
        .ota_batch(&id)
        .await?
        .ok_or_else(|| AppError::not_found("batch not found"))?;
    if !user.can_access_org(&batch.org_name) {
        return Err(AppError::not_found("batch not found"));
    }
    if !state.db.reject_ota_batch(&id).await? {
        return Err(AppError::conflict("批次不在待审批状态"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "ota.batch.reject",
            &id,
            "rejected",
        )
        .await?;
    Ok(Json(json!({"id": id, "approval_status": "rejected"})))
}
