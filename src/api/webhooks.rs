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

fn allow_private() -> bool {
    std::env::var("TSP_WEBHOOK_ALLOW_PRIVATE")
        .map(|value| matches!(value.as_str(), "1" | "true" | "on" | "yes"))
        .unwrap_or(false)
}

fn is_forbidden(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
        }
        std::net::IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || ip.is_multicast()
        }
    }
}

async fn validate_url(url: &str) -> Result<(), AppError> {
    let url = url.trim();
    if url.len() > 512 {
        return Err(AppError::bad_request("url must be <=512 bytes"));
    }
    let parsed = reqwest::Url::parse(url)
        .map_err(|_| AppError::bad_request("url must be a valid http(s) URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::bad_request("url must use http(s)"));
    }
    if allow_private() {
        return Ok(());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::bad_request("url requires a host"))?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| AppError::bad_request("webhook host cannot be resolved"))?;
    let mut resolved = false;
    for addr in addrs {
        resolved = true;
        if is_forbidden(addr.ip()) {
            return Err(AppError::bad_request(
                "webhook host resolves to a private address",
            ));
        }
    }
    if !resolved {
        return Err(AppError::bad_request("webhook host has no address"));
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateWebhook>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_admin()?;
    validate_url(&payload.url).await?;
    if state.db.count_webhooks_for_org(&user.org_name).await?
        >= state.config.max_webhooks_per_org as i64
    {
        return Err(AppError::conflict(
            "webhook quota exceeded for organization",
        ));
    }
    let secret = payload
        .secret
        .filter(|secret| !secret.trim().is_empty())
        .unwrap_or_else(|| format!("whsec_{}", uuid::Uuid::new_v4().simple()));
    let id = state
        .db
        .create_webhook(&user.org_name, payload.url.trim(), &secret)
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "webhook.create",
            &id,
            &format!("org={};url={}", user.org_name, payload.url.trim()),
        )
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
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "webhook.delete",
            &id,
            "",
        )
        .await?;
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
    if let Err(error) = state
        .db
        .record_webhook_delivery(
            &hook.id,
            "webhook.test",
            &body,
            outcome.delivered,
            outcome.attempts,
            outcome.error.as_deref(),
        )
        .await
    {
        tracing::warn!(%error, webhook = %hook.id, "failed to record webhook delivery");
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "webhook.test",
            &hook.id,
            "",
        )
        .await?;
    Ok(Json(json!({
        "attempts": outcome.attempts,
        "status": outcome.status,
        "delivered": outcome.delivered,
        "error": outcome.error
    })))
}

pub async fn deliveries(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    if state.db.webhook(&id).await?.is_none() {
        return Err(AppError::not_found("webhook not found"));
    }
    let rows = state.db.list_webhook_deliveries(&id, 50).await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(|row| json!({
            "id": row.id,
            "event": row.event,
            "status": row.status,
            "attempts": row.attempts,
            "last_error": row.last_error,
            "created_at": row.created_at,
            "delivered_at": row.delivered_at,
        })).collect::<Vec<_>>()
    })))
}

pub async fn replay(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, delivery_id)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let hook = state
        .db
        .webhook(&id)
        .await?
        .ok_or_else(|| AppError::not_found("webhook not found"))?;
    let delivery = state
        .db
        .webhook_delivery(&delivery_id)
        .await?
        .ok_or_else(|| AppError::not_found("delivery not found"))?;
    if delivery.webhook_id != hook.id {
        return Err(AppError::bad_request("delivery does not belong to webhook"));
    }
    if delivery.status != "failed" {
        return Err(AppError::bad_request(
            "only failed deliveries can be replayed",
        ));
    }
    let outcome = services::webhook::deliver(&hook, &delivery.event, &delivery.payload).await;
    state.db.mark_delivery_replayed(&delivery.id).await?;
    let new_id = state
        .db
        .record_webhook_delivery(
            &hook.id,
            &delivery.event,
            &delivery.payload,
            outcome.delivered,
            outcome.attempts,
            outcome.error.as_deref(),
        )
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "webhook.replay",
            &hook.id,
            &format!("delivery={}", delivery.id),
        )
        .await?;
    Ok(Json(json!({
        "delivery_id": new_id,
        "replayed_from": delivery.id,
        "attempts": outcome.attempts,
        "status": outcome.status,
        "delivered": outcome.delivered
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssrf_blocks_loopback_and_private_ranges() {
        assert!(is_forbidden("127.0.0.1".parse().unwrap()));
        assert!(is_forbidden("10.0.0.1".parse().unwrap()));
        assert!(is_forbidden("192.168.1.1".parse().unwrap()));
        assert!(is_forbidden("169.254.1.1".parse().unwrap()));
        assert!(is_forbidden("::1".parse().unwrap()));
        assert!(!is_forbidden("8.8.8.8".parse().unwrap()));
    }
}
