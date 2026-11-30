//! Webhook delivery: HMAC signing, bounded retries and Alert fanout.

use hmac::{Hmac, Mac};
use serde::Serialize;
use sha2::Sha256;

use crate::{db::webhooks::WebhookRecord, realtime::RealtimeEvent, state::AppState};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize)]
pub struct DeliveryOutcome {
    pub attempts: u8,
    pub status: Option<u16>,
    pub delivered: bool,
    pub error: Option<String>,
}

fn sign(secret: &str, timestamp: i64, body: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(body);
    format!(
        "sha256={}",
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

fn allow_private() -> bool {
    std::env::var("TSP_WEBHOOK_ALLOW_PRIVATE")
        .map(|value| matches!(value.as_str(), "1" | "true" | "on" | "yes"))
        .unwrap_or(false)
}

fn forbidden(ip: std::net::IpAddr) -> bool {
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

/// Re-resolve at delivery time and pin the client to the validated address.
/// This closes the create-time-only DNS rebinding gap.
async fn delivery_client(url: &str) -> Result<reqwest::Client, String> {
    let parsed = reqwest::Url::parse(url).map_err(|error| error.to_string())?;
    let builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5));
    if allow_private() {
        return builder.build().map_err(|error| error.to_string());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| "missing host".to_string())?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|error| error.to_string())?;
    let Some(addr) = addrs.into_iter().find(|addr| !forbidden(addr.ip())) else {
        return Err("webhook host resolves to a private address".to_string());
    };
    builder
        .resolve(host, addr)
        .build()
        .map_err(|error| error.to_string())
}

pub async fn deliver(hook: &WebhookRecord, event: &str, payload: &str) -> DeliveryOutcome {
    let timestamp = chrono::Utc::now().timestamp();
    let signature = sign(&hook.secret, timestamp, payload.as_bytes());
    let client = match delivery_client(&hook.url).await {
        Ok(client) => client,
        Err(error) => {
            return DeliveryOutcome {
                attempts: 0,
                status: None,
                delivered: false,
                error: Some(error),
            };
        }
    };
    let mut attempts = 0u8;
    let mut status = None;
    let mut last_error = None;
    for delay in [0u64, 200, 500] {
        if delay > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        }
        attempts += 1;
        match client
            .post(&hook.url)
            .header("content-type", "application/json")
            .header("x-tsp-signature", &signature)
            .header("x-tsp-timestamp", timestamp.to_string())
            .header("x-tsp-event", event)
            .body(payload.to_string())
            .send()
            .await
        {
            Ok(response) if response.status().is_success() => {
                return DeliveryOutcome {
                    attempts,
                    status: Some(response.status().as_u16()),
                    delivered: true,
                    error: None,
                };
            }
            Ok(response) => {
                status = Some(response.status().as_u16());
                last_error = Some(format!("HTTP {}", response.status()));
            }
            Err(error) => last_error = Some(error.to_string()),
        }
    }
    DeliveryOutcome {
        attempts,
        status,
        delivered: false,
        error: last_error,
    }
}

/// Subscribe to Alert events and deliver them to every active webhook.
/// Tenant filtering is intentionally deferred; current delivery is global.
pub fn spawn_alert_dispatcher(state: AppState) {
    tokio::spawn(async move {
        let mut events = state.bus.subscribe();
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "webhook alert subscriber lagged");
                    continue;
                }
                Err(_) => break,
            };
            let RealtimeEvent::Alert { alert } = event else {
                continue;
            };
            let payload = match serde_json::to_string(&alert) {
                Ok(payload) => payload,
                Err(error) => {
                    tracing::warn!(%error, "failed to encode alert webhook payload");
                    continue;
                }
            };
            let org_name = state
                .db
                .vehicle_org_name(&alert.vehicle_id)
                .await
                .unwrap_or(None);
            let hooks = match state.db.list_webhooks_for_org(org_name.as_deref()).await {
                Ok(hooks) => hooks,
                Err(error) => {
                    tracing::warn!(%error, "failed to load webhooks");
                    continue;
                }
            };
            for hook in hooks.into_iter().filter(|hook| hook.active) {
                let outcome = deliver(&hook, "alert", &payload).await;
                if let Err(error) = state
                    .db
                    .record_webhook_delivery(
                        &hook.id,
                        "alert",
                        &payload,
                        outcome.delivered,
                        outcome.attempts,
                        outcome.error.as_deref(),
                    )
                    .await
                {
                    tracing::warn!(%error, webhook = %hook.id, "failed to record webhook delivery");
                }
                if !outcome.delivered {
                    tracing::warn!(
                        webhook = %hook.id,
                        attempts = outcome.attempts,
                        error = ?outcome.error,
                        "alert webhook delivery failed"
                    );
                }
            }
        }
    });
}

/// Retry failed deliveries once per minute. Each failed delivery is replayed
/// at most once automatically; manual replay remains available after that.
pub fn spawn_dead_letter_retrier(state: AppState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            let due = match state.db.due_failed_webhook_deliveries(20).await {
                Ok(due) => due,
                Err(error) => {
                    tracing::warn!(%error, "failed to load webhook dead letters");
                    continue;
                }
            };
            for delivery in due {
                let Some(hook) = state.db.webhook(&delivery.webhook_id).await.ok().flatten() else {
                    let _ = state.db.mark_delivery_replayed(&delivery.id).await;
                    continue;
                };
                let outcome = deliver(&hook, &delivery.event, &delivery.payload).await;
                if let Err(error) = state
                    .db
                    .record_webhook_delivery(
                        &hook.id,
                        &delivery.event,
                        &delivery.payload,
                        outcome.delivered,
                        outcome.attempts,
                        outcome.error.as_deref(),
                    )
                    .await
                {
                    tracing::warn!(%error, "failed to record automatic webhook replay");
                }
                let _ = state.db.mark_delivery_replayed(&delivery.id).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn delivery_rechecks_private_targets() {
        std::env::remove_var("TSP_WEBHOOK_ALLOW_PRIVATE");
        let hook = WebhookRecord {
            id: "hook".to_string(),
            org_name: String::new(),
            url: "http://127.0.0.1:9/hook".to_string(),
            secret: "secret".to_string(),
            active: true,
            created_at: String::new(),
        };
        let outcome = deliver(&hook, "alert", "{}").await;
        assert!(!outcome.delivered);
        assert_eq!(outcome.attempts, 0);
        assert!(outcome
            .error
            .as_deref()
            .is_some_and(|error| error.contains("private")));
    }
}
