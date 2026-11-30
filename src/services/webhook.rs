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

pub async fn deliver(hook: &WebhookRecord, event: &str, payload: &str) -> DeliveryOutcome {
    let timestamp = chrono::Utc::now().timestamp();
    let signature = sign(&hook.secret, timestamp, payload.as_bytes());
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return DeliveryOutcome {
                attempts: 0,
                status: None,
                delivered: false,
                error: Some(error.to_string()),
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
