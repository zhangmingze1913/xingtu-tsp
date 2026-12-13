//! Vehicle activation and owner binding.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{auth::AuthUser, error::AppError, state::AppState};

#[derive(Debug, Serialize)]
pub struct ActivationInfo {
    pub vehicle_id: String,
    pub status: String,
    pub expires_at: Option<String>,
    pub activated_by: Option<String>,
    pub activated_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ActivateRequest {
    pub code: String,
}

fn code_hash(code: &str) -> String {
    Sha256::digest(code.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn new_code() -> String {
    let raw = uuid::Uuid::new_v4().simple().to_string();
    format!("TSP-{}", raw[..12].to_ascii_uppercase())
}

async fn access_vehicle(
    state: &AppState,
    user: &AuthUser,
    vehicle_id: &str,
) -> Result<crate::models::VehicleDetail, AppError> {
    let vehicle = state
        .db
        .get_vehicle(vehicle_id)
        .await?
        .ok_or_else(|| AppError::not_found("车辆不存在"))?;
    if !user.can_access_org(&vehicle.vehicle.org_name) {
        return Err(AppError::forbidden("无权访问该车辆"));
    }
    Ok(vehicle)
}

fn is_expired(value: Option<&str>) -> bool {
    value
        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
        .map(|value| value.with_timezone(&Utc) < Utc::now())
        .unwrap_or(true)
}

fn info(record: crate::db::vehicle_activation::VehicleActivation) -> ActivationInfo {
    ActivationInfo {
        vehicle_id: record.vehicle_id,
        status: record.status,
        expires_at: record.code_expires_at,
        activated_by: record.activated_by,
        activated_at: record.activated_at,
    }
}

pub async fn get(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<ActivationInfo>, AppError> {
    access_vehicle(&state, &user, &id).await?;
    let record = state
        .db
        .vehicle_activation(&id)
        .await?
        .ok_or_else(|| AppError::not_found("车辆尚未生成激活记录"))?;
    Ok(Json(info(record)))
}

pub async fn issue(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_write()?;
    let vehicle = access_vehicle(&state, &user, &id).await?;
    if let Some(record) = state.db.vehicle_activation(&id).await? {
        if record.status == "active" {
            return Err(AppError::conflict("车辆已激活"));
        }
    }
    let code = new_code();
    let expires_at = (Utc::now() + Duration::hours(24)).to_rfc3339();
    state
        .db
        .issue_vehicle_activation(
            &id,
            &vehicle.vehicle.org_name,
            &code_hash(&code),
            &expires_at,
        )
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.activation.issue",
            &id,
            "",
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "vehicle_id": id,
            "status": "pending",
            "code": code,
            "expires_at": expires_at,
            "warning": "activation code is shown once"
        })),
    ))
}

pub async fn activate(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<ActivateRequest>,
) -> Result<Json<ActivationInfo>, AppError> {
    user.require_write()?;
    access_vehicle(&state, &user, &id).await?;
    let since = crate::util::iso_from_now_minutes(-15);
    if state.db.activation_failure_count(&id, &since).await? >= 5 {
        return Err(AppError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "激活尝试过多，请 15 分钟后重试",
        ));
    }
    let record = state
        .db
        .vehicle_activation(&id)
        .await?
        .ok_or_else(|| AppError::not_found("车辆尚未生成激活记录"))?;
    let submitted = code_hash(payload.code.trim());
    if record.status == "active" {
        if record.code_hash.as_deref() == Some(submitted.as_str()) {
            state
                .db
                .bind_vehicle_owner(&id, &user.id, &user.username, "owner")
                .await?;
            return Ok(Json(info(record)));
        }
        return Err(AppError::conflict("车辆已激活"));
    }
    let expired = is_expired(record.code_expires_at.as_deref());
    if expired {
        state
            .db
            .audit(
                Some(&user.id),
                Some(&user.username),
                "vehicle.activation.failed",
                &id,
                "expired",
            )
            .await?;
        return Err(AppError::bad_request("激活码已过期"));
    }
    if record.code_hash.as_deref() != Some(submitted.as_str()) {
        state
            .db
            .audit(
                Some(&user.id),
                Some(&user.username),
                "vehicle.activation.failed",
                &id,
                "invalid_code",
            )
            .await?;
        return Err(AppError::bad_request("激活码无效"));
    }
    if !state.db.activate_vehicle(&id, &user.username).await? {
        return Err(AppError::conflict("车辆状态已变化，请重试"));
    }
    state
        .db
        .bind_vehicle_owner(&id, &user.id, &user.username, "owner")
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.activation.complete",
            &id,
            "",
        )
        .await?;
    let record = state
        .db
        .vehicle_activation(&id)
        .await?
        .ok_or_else(|| AppError::not_found("车辆激活记录不存在"))?;
    Ok(Json(info(record)))
}

pub async fn owners(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    access_vehicle(&state, &user, &id).await?;
    let owners = state.db.list_vehicle_owners(&id).await?;
    Ok(Json(json!({"items": owners})))
}

#[derive(Debug, Deserialize)]
pub struct BindOwnerRequest {
    pub user_id: String,
    pub role: Option<String>,
}

pub async fn bind_owner(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<BindOwnerRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_write()?;
    let vehicle = access_vehicle(&state, &user, &id).await?;
    let role = payload.role.as_deref().unwrap_or("driver");
    if !matches!(role, "owner" | "driver") {
        return Err(AppError::bad_request("role must be owner/driver"));
    }
    let target = state
        .db
        .find_user_by_id(payload.user_id.trim())
        .await?
        .ok_or_else(|| AppError::not_found("用户不存在"))?;
    if !user.is_admin() && target.org_name != vehicle.vehicle.org_name {
        return Err(AppError::forbidden("不能绑定其他组织的用户"));
    }
    state
        .db
        .bind_vehicle_owner(&id, &target.id, &target.username, role)
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.owner.bind",
            &id,
            &format!("user={};role={role}", target.username),
        )
        .await?;
    let owners = state.db.list_vehicle_owners(&id).await?;
    Ok((StatusCode::CREATED, Json(json!({"items": owners}))))
}

pub async fn unbind_owner(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, user_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    access_vehicle(&state, &user, &id).await?;
    let owners = state.db.list_vehicle_owners(&id).await?;
    let target = owners
        .iter()
        .find(|owner| owner.user_id == user_id)
        .ok_or_else(|| AppError::not_found("车主/驾驶员不存在"))?;
    if target.role == "owner" && owners.iter().filter(|owner| owner.role == "owner").count() <= 1 {
        return Err(AppError::conflict("不能移除最后一位车主"));
    }
    if !state.db.unbind_vehicle_owner(&id, &user_id).await? {
        return Err(AppError::not_found("车主/驾驶员不存在"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.owner.unbind",
            &id,
            &format!("user_id={user_id}"),
        )
        .await?;
    Ok(Json(json!({"user_id": user_id, "unbound": true})))
}

pub async fn owner_candidates(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let vehicle = access_vehicle(&state, &user, &id).await?;
    let users = state
        .db
        .list_assignable_users(&id, &vehicle.vehicle.org_name)
        .await?;
    let items: Vec<Value> = users
        .into_iter()
        .map(|user| {
            json!({
                "id": user.id,
                "username": user.username,
                "display_name": user.display_name,
                "role": user.role
            })
        })
        .collect();
    Ok(Json(json!({"items": items})))
}

#[derive(Debug, Deserialize)]
pub struct TransferOwnerRequest {
    pub to_user_id: String,
}

pub async fn transfer_owner(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, user_id)): Path<(String, String)>,
    Json(payload): Json<TransferOwnerRequest>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    let vehicle = access_vehicle(&state, &user, &id).await?;
    let owners = state.db.list_vehicle_owners(&id).await?;
    let source = owners
        .iter()
        .find(|owner| owner.user_id == user_id && owner.role == "owner")
        .ok_or_else(|| AppError::not_found("原车主不存在"))?;
    if payload.to_user_id.trim() == source.user_id {
        return Err(AppError::bad_request("不能转让给原车主"));
    }
    let target = state
        .db
        .find_user_by_id(payload.to_user_id.trim())
        .await?
        .ok_or_else(|| AppError::not_found("目标用户不存在"))?;
    if !user.is_admin() && target.org_name != vehicle.vehicle.org_name {
        return Err(AppError::forbidden("不能转让给其他组织的用户"));
    }
    state
        .db
        .bind_vehicle_owner(&id, &target.id, &target.username, "owner")
        .await?;
    if !state.db.unbind_vehicle_owner(&id, &source.user_id).await? {
        return Err(AppError::conflict("原车主状态已变化"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.owner.transfer",
            &id,
            &format!("from={};to={}", source.username, target.username),
        )
        .await?;
    let owners = state.db.list_vehicle_owners(&id).await?;
    Ok(Json(json!({"items": owners})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_expiry_is_strict() {
        assert!(is_expired(None));
        assert!(is_expired(Some("2000-01-01T00:00:00Z")));
        assert!(!is_expired(Some("2999-01-01T00:00:00Z")));
        assert!(is_expired(Some("not-a-time")));
    }
}
