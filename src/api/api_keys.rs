//! Admin API-key lifecycle endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{auth::AuthUser, error::AppError, state::AppState};

#[derive(Debug, Deserialize)]
pub struct CreateApiKey {
    pub name: String,
    pub role: Option<String>,
    pub org_name: Option<String>,
}

fn hash_key(key: &str) -> String {
    Sha256::digest(key.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateApiKey>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_admin()?;
    let name = payload.name.trim();
    if name.is_empty() || name.chars().count() > 128 {
        return Err(AppError::bad_request("name must be 1..=128 characters"));
    }
    let role = payload.role.as_deref().unwrap_or("viewer");
    if !matches!(role, "admin" | "operator" | "viewer") {
        return Err(AppError::bad_request("role must be admin/operator/viewer"));
    }
    let org_name = payload.org_name.as_deref().unwrap_or("").trim();
    if state.db.count_api_keys_for_org(org_name).await? >= state.config.max_api_keys_per_org as i64
    {
        return Err(AppError::conflict(
            "API key quota exceeded for organization",
        ));
    }
    let key = format!("tsp_{}", uuid::Uuid::new_v4().simple());
    let prefix: String = key.chars().take(12).collect();
    let id = state
        .db
        .create_api_key(org_name, name, &hash_key(&key), &prefix, role)
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "api_key.create",
            &id,
            &format!("name={name};role={role};org={org_name}"),
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "name": name,
            "role": role,
            "org_name": org_name,
            "prefix": prefix,
            "key": key,
            "warning": "store this key now; it is not shown again"
        })),
    ))
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let keys = state.db.list_api_keys().await?;
    Ok(Json(json!({
        "items": keys.into_iter().map(|key| json!({
            "id": key.id,
            "name": key.name,
            "role": key.role,
            "org_name": key.org_name,
            "prefix": key.prefix,
            "created_at": key.created_at,
            "last_used_at": key.last_used_at,
            "revoked_at": key.revoked_at,
        })).collect::<Vec<_>>()
    })))
}

pub async fn revoke(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let revoked = state.db.revoke_api_key(&id).await?;
    if !revoked {
        return Err(AppError::not_found("API key not found or already revoked"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "api_key.revoke",
            &id,
            "",
        )
        .await?;
    Ok(Json(json!({"id": id, "revoked": true})))
}

pub async fn rotate(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let key = format!("tsp_{}", uuid::Uuid::new_v4().simple());
    let prefix: String = key.chars().take(12).collect();
    if !state
        .db
        .rotate_api_key(&id, &hash_key(&key), &prefix)
        .await?
    {
        return Err(AppError::not_found("API key not found or revoked"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "api_key.rotate",
            &id,
            "",
        )
        .await?;
    Ok(Json(json!({
        "id": id,
        "prefix": prefix,
        "key": key,
        "warning": "old key is invalid now; store this key"
    })))
}

pub async fn usage(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let rows = state.db.list_api_key_usage(&id).await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(|(day, requests)| json!({
            "day": day,
            "requests": requests
        })).collect::<Vec<_>>()
    })))
}

pub async fn org_usage(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let rate = state.config.billing_rate_per_1k_requests;
    let rows = state.db.org_api_usage().await?;
    Ok(Json(json!({
        "rate_per_1k_requests": rate,
        "items": rows.into_iter().map(|row| {
            let cost = (row.requests as f64 / 1000.0) * rate;
            json!({
                "org_name": row.org_name,
                "day": row.day,
                "requests": row.requests,
                "estimated_cost": (cost * 10000.0).round() / 10000.0
            })
        }).collect::<Vec<_>>()
    })))
}

pub async fn reseller_usage(
    State(state): State<AppState>,
    user: AuthUser,
    Path(parent): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let mappings = state.db.list_resellers().await?;
    let children: Vec<String> = mappings
        .into_iter()
        .filter(|(parent_org, _)| parent_org == &parent)
        .map(|(_, child_org)| child_org)
        .collect();
    if children.is_empty() {
        return Err(AppError::not_found("reseller has no child organizations"));
    }
    let rows = state.db.org_api_usage().await?;
    let rate = state.config.billing_rate_per_1k_requests;
    let items: Vec<Value> = rows
        .into_iter()
        .filter(|row| children.contains(&row.org_name))
        .map(|row| {
            let cost = (row.requests as f64 / 1000.0) * rate;
            json!({
                "org_name": row.org_name,
                "day": row.day,
                "requests": row.requests,
                "estimated_cost": (cost * 10000.0).round() / 10000.0
            })
        })
        .collect();
    let total: i64 = items
        .iter()
        .map(|item| item["requests"].as_i64().unwrap_or(0))
        .sum();
    let estimated: f64 = (total as f64 / 1000.0) * rate;
    Ok(Json(json!({
        "parent_org": parent,
        "children": children,
        "rate_per_1k_requests": rate,
        "total_requests": total,
        "estimated_cost": (estimated * 10000.0).round() / 10000.0,
        "items": items
    })))
}
