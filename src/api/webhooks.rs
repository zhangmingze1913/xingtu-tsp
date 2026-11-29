//! Webhook subscription admin and signed test delivery.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{auth::AuthUser, error::AppError, services, state::AppState};

#[derive(Debug, Deserialize)]
pub struct CreateWebhook {
    pub url: String,
    pub secret: Option<String>,
}

fn validate_url(url: &str) -> Result<(), AppError> {
    let url = url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 512 {
        return Err(AppError::bad_request("url must be http(s) and <=512 bytes"));
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateWebhook>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_admin()?;
    validate_url(&payload.url)?;
    let secret = payload
        .secret
        .filter(|secret| !secret.trim().is_empty())
        .unwrap_or_else(|| format!("whsec_{}", uuid::Uuid::new_v4().simple()));
    let id = state
        .db
        .create_webhook(&user.org_name, payload.url.trim(), &secret)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "url": payload.url.trim(),
            "secret": secret,
            "warning": "store this secret; it is not shown again"
        })),
    ))
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let hooks = state.db.list_webhooks().await?;
    Ok(Json(json!({
        "items": hooks.into_iter().map(|hook| json!({
            "id": hook.id,
            "org_name": hook.org_name,
            "url": hook.url,
            "active": hook.active,
            "created_at": hook.created_at,
        })).collect::<Vec<_>>()
    })))
}

pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    if !state.db.delete_webhook(&id).await? {
        return Err(AppError::not_found("webhook not found"));
    }
    Ok(Json(json!({"id": id, "deleted": true})))
}

pub async fn test(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let hook = state
        .db
        .webhook(&id)
        .await?
        .ok_or_else(|| AppError::not_found("webhook not found"))?;
    if !hook.active {
        return Err(AppError::bad_request("webhook is inactive"));
    }
    let body = json!({
        "event": "webhook.test",
        "webhook_id": hook.id,
        "ts": crate::util::now_iso(),
    })
    .to_string();
    let outcome = services::webhook::deliver(&hook, "webhook.test", &body).await;
    Ok(Json(json!({
        "attempts": outcome.attempts,
        "status": outcome.status,
        "delivered": outcome.delivered,
        "error": outcome.error
    })))
}
