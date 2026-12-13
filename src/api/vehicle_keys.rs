//! Digital vehicle keys and key-authorized remote commands.

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    auth::AuthUser,
    error::AppError,
    models::{Command, CreateCommandRequest},
    services,
    state::AppState,
};

use super::vehicles::require_vehicle;

const ALLOWED_COMMANDS: &[&str] = &[
    "lock",
    "unlock",
    "start",
    "stop",
    "ac_on",
    "ac_off",
    "flash",
    "honk",
    "find",
    "charge_start",
    "charge_stop",
    "window_close",
];

#[derive(Debug, Deserialize)]
pub struct RenewKeyRequest {
    pub ttl_hours: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateKeyRequest {
    pub subject_type: String,
    pub subject_name: String,
    pub permissions: Option<Vec<String>>,
    pub ttl_hours: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct KeyInfo {
    pub id: String,
    pub subject_type: String,
    pub subject_name: String,
    pub permissions: Vec<String>,
    pub valid_from: String,
    pub valid_until: String,
    pub status: String,
    pub revoked_at: Option<String>,
}

fn hash_key(key: &str) -> String {
    Sha256::digest(key.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn new_key() -> String {
    format!(
        "VK-{}",
        uuid::Uuid::new_v4()
            .simple()
            .to_string()
            .to_ascii_uppercase()
    )
}

fn default_permissions(subject_type: &str) -> Vec<String> {
    let permissions: &[&str] = match subject_type {
        "owner" => &[
            "lock",
            "unlock",
            "start",
            "stop",
            "ac_on",
            "ac_off",
            "flash",
            "honk",
            "find",
            "charge_start",
            "charge_stop",
            "window_close",
        ],
        "driver" => &["lock", "unlock", "start", "stop", "ac_on", "ac_off"],
        _ => &["unlock"],
    };
    permissions
        .iter()
        .map(|value| (*value).to_string())
        .collect()
}

fn normalize_permissions(
    subject_type: &str,
    requested: Option<Vec<String>>,
) -> Result<Vec<String>, AppError> {
    let mut values = requested.unwrap_or_else(|| default_permissions(subject_type));
    values.sort();
    values.dedup();
    if values.is_empty()
        || values
            .iter()
            .any(|value| !ALLOWED_COMMANDS.contains(&value.as_str()))
    {
        return Err(AppError::bad_request(
            "permissions contain an unsupported command",
        ));
    }
    Ok(values)
}

fn parse_time(value: &str) -> Option<chrono::DateTime<Utc>> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

fn key_active(key: &crate::db::vehicle_keys::VehicleKey) -> bool {
    if key.revoked_at.is_some() {
        return false;
    }
    let now = Utc::now();
    let Some(from) = parse_time(&key.valid_from) else {
        return false;
    };
    let Some(until) = parse_time(&key.valid_until) else {
        return false;
    };
    now >= from && now <= until
}

fn key_info(key: crate::db::vehicle_keys::VehicleKey) -> KeyInfo {
    let status = if key.revoked_at.is_some() {
        "revoked"
    } else if key_active(&key) {
        "active"
    } else {
        "expired"
    };
    KeyInfo {
        id: key.id,
        subject_type: key.subject_type,
        subject_name: key.subject_name,
        permissions: key
            .permissions
            .split(',')
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .collect(),
        valid_from: key.valid_from,
        valid_until: key.valid_until,
        status: status.to_string(),
        revoked_at: key.revoked_at,
    }
}

pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    require_vehicle(&state, &user, &id).await?;
    let rows = state.db.list_vehicle_keys(&id).await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(key_info).collect::<Vec<_>>()
    })))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<CreateKeyRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_write()?;
    let vehicle = require_vehicle(&state, &user, &id).await?;
    if !matches!(payload.subject_type.as_str(), "owner" | "driver" | "guest") {
        return Err(AppError::bad_request(
            "subject_type must be owner/driver/guest",
        ));
    }
    let name = payload.subject_name.trim();
    if name.is_empty() || name.chars().count() > 128 {
        return Err(AppError::bad_request(
            "subject_name must be 1..=128 characters",
        ));
    }
    let permissions = normalize_permissions(&payload.subject_type, payload.permissions)?;
    let ttl = payload.ttl_hours.unwrap_or(24).clamp(1, 8760);
    let now = Utc::now();
    let valid_from = now.to_rfc3339();
    let valid_until = (now + Duration::hours(ttl)).to_rfc3339();
    let key = new_key();
    let id_key = uuid::Uuid::new_v4().to_string();
    state
        .db
        .create_vehicle_key(
            &id_key,
            &id,
            &vehicle.vehicle.org_name,
            &payload.subject_type,
            name,
            &permissions.join(","),
            &hash_key(&key),
            &valid_from,
            &valid_until,
            &user.username,
        )
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.key.create",
            &id_key,
            &format!("vehicle={id};subject={name};type={}", payload.subject_type),
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id_key,
            "vehicle_id": id,
            "key": key,
            "subject_type": payload.subject_type,
            "subject_name": name,
            "permissions": permissions,
            "valid_from": valid_from,
            "valid_until": valid_until,
            "warning": "key is shown once"
        })),
    ))
}

pub async fn revoke(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, key_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    require_vehicle(&state, &user, &id).await?;
    if !state.db.revoke_vehicle_key(&id, &key_id).await? {
        return Err(AppError::not_found("key not found or already revoked"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.key.revoke",
            &key_id,
            &format!("vehicle={id}"),
        )
        .await?;
    Ok(Json(json!({"id": key_id, "revoked": true})))
}

pub async fn key_command(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<CreateCommandRequest>,
) -> Result<(StatusCode, Json<Command>), AppError> {
    let raw_key = headers
        .get("x-vehicle-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::unauthorized("missing vehicle key"))?;
    let key = state
        .db
        .vehicle_key_by_hash(&hash_key(raw_key))
        .await?
        .ok_or_else(|| AppError::unauthorized("invalid vehicle key"))?;
    if key.vehicle_id != id || key.revoked_at.is_some() || !key_active(&key) {
        return Err(AppError::unauthorized("vehicle key is not active"));
    }
    if !key
        .permissions
        .split(',')
        .any(|permission| permission == payload.command)
    {
        return Err(AppError::forbidden("vehicle key lacks command permission"));
    }
    let nonce = headers
        .get("x-vehicle-nonce")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| (8..=128).contains(&value.chars().count()))
        .ok_or_else(|| AppError::bad_request("x-vehicle-nonce must be 8..=128 characters"))?;
    if !state.db.use_key_nonce(&key.id, nonce).await? {
        return Err(AppError::conflict("vehicle key nonce already used"));
    }
    if state.config.command_mode == "disabled" {
        return Err(AppError::conflict("remote command channel is disabled"));
    }
    let vehicle = state
        .db
        .get_vehicle(&id)
        .await?
        .ok_or_else(|| AppError::not_found("vehicle not found"))?;
    let actor = format!("key:{}:{}", key.subject_type, key.subject_name);
    let command = state
        .db
        .create_command(&id, &payload.command, payload.payload, &actor)
        .await?;
    state
        .db
        .audit(
            None,
            Some(&actor),
            "command.dispatch.key",
            &command.id,
            &format!("vehicle={}", vehicle.vehicle.id),
        )
        .await?;
    services::commands::dispatch(state.clone(), command.clone());
    Ok((StatusCode::ACCEPTED, Json(command)))
}

pub async fn renew(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, key_id)): Path<(String, String)>,
    Json(payload): Json<RenewKeyRequest>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    require_vehicle(&state, &user, &id).await?;
    let key = state
        .db
        .vehicle_key(&id, &key_id)
        .await?
        .ok_or_else(|| AppError::not_found("key not found"))?;
    if key.revoked_at.is_some() {
        return Err(AppError::not_found("key not found"));
    }
    if !key_active(&key) {
        return Err(AppError::conflict("expired keys must be rotated"));
    }
    let Some(valid_from) = parse_time(&key.valid_from) else {
        return Err(AppError::conflict("key validity is invalid"));
    };
    let Some(old_until) = parse_time(&key.valid_until) else {
        return Err(AppError::conflict("key validity is invalid"));
    };
    let ttl = payload.ttl_hours.unwrap_or(24).clamp(1, 8760);
    let max_until = valid_from + Duration::hours(8760);
    let new_until = (Utc::now() + Duration::hours(ttl)).min(max_until);
    if new_until <= old_until {
        return Err(AppError::conflict(
            "key already reaches its maximum lifetime",
        ));
    }
    let new_until_text = new_until.to_rfc3339();
    if !state
        .db
        .renew_vehicle_key(&id, &key_id, &new_until_text)
        .await?
    {
        return Err(AppError::conflict("key could not be renewed"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.key.renew",
            &key_id,
            &format!("vehicle={id};valid_until={new_until_text}"),
        )
        .await?;
    Ok(Json(json!({
        "id": key_id,
        "valid_until": new_until_text,
        "max_lifetime_hours": 8760
    })))
}

pub async fn rotate(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, key_id)): Path<(String, String)>,
    Json(payload): Json<RenewKeyRequest>,
) -> Result<Json<Value>, AppError> {
    user.require_write()?;
    require_vehicle(&state, &user, &id).await?;
    let key = state
        .db
        .vehicle_key(&id, &key_id)
        .await?
        .ok_or_else(|| AppError::not_found("key not found"))?;
    if key.revoked_at.is_some() {
        return Err(AppError::not_found("key not found"));
    }
    let ttl = payload.ttl_hours.unwrap_or(24).clamp(1, 8760);
    let now = Utc::now();
    let valid_from = now.to_rfc3339();
    let valid_until = (now + Duration::hours(ttl)).to_rfc3339();
    let new_key_text = new_key();
    let new_id = uuid::Uuid::new_v4().to_string();
    if !state
        .db
        .rotate_vehicle_key(
            &id,
            &key_id,
            &new_id,
            &hash_key(&new_key_text),
            &key.permissions,
            &valid_from,
            &valid_until,
            &user.username,
        )
        .await?
    {
        return Err(AppError::not_found("key not found"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "vehicle.key.rotate",
            &key_id,
            &format!("vehicle={id};new_key={new_id}"),
        )
        .await?;
    Ok(Json(json!({
        "id": new_id,
        "rotated_from": key_id,
        "key": new_key_text,
        "permissions": key.permissions.split(',').collect::<Vec<_>>(),
        "valid_from": valid_from,
        "valid_until": valid_until,
        "warning": "key is shown once"
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_permissions_and_time_are_strict() {
        assert_eq!(
            normalize_permissions("guest", None).unwrap(),
            vec!["unlock"]
        );
        assert!(normalize_permissions("owner", Some(vec!["root".into()])).is_err());
        let key = crate::db::vehicle_keys::VehicleKey {
            id: "k".into(),
            vehicle_id: "v".into(),
            org_name: "o".into(),
            subject_type: "owner".into(),
            subject_name: "n".into(),
            permissions: "lock".into(),
            key_hash: "h".into(),
            valid_from: "2000-01-01T00:00:00Z".into(),
            valid_until: "2999-01-01T00:00:00Z".into(),
            revoked_at: None,
        };
        assert!(key_active(&key));
        let mut revoked = key.clone();
        revoked.revoked_at = Some("2020-01-01T00:00:00Z".into());
        assert!(!key_active(&revoked));
        let mut expired = key;
        expired.valid_until = "2000-01-02T00:00:00Z".into();
        assert!(!key_active(&expired));
    }
}
