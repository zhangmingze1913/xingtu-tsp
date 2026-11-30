//! Webhook subscriptions.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone)]
pub struct WebhookRecord {
    pub id: String,
    pub org_name: String,
    pub url: String,
    pub secret: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct WebhookDelivery {
    pub id: String,
    pub webhook_id: String,
    pub event: String,
    pub payload: String,
    pub status: String,
    pub attempts: i64,
    pub last_error: Option<String>,
    pub created_at: String,
    pub delivered_at: Option<String>,
}

impl Db {
    pub async fn count_webhooks_for_org(&self, org_name: &str) -> AppResult<i64> {
        let row = self
            .query("SELECT COUNT(*) FROM webhooks WHERE org_name = ?1")
            .bind(org_name)
            .fetch_one(self.pool())
            .await?;
        Ok(row.get(0))
    }

    pub async fn create_webhook(
        &self,
        org_name: &str,
        url: &str,
        secret: &str,
    ) -> AppResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        self.query(
            "INSERT INTO webhooks (id, org_name, url, secret, active, created_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5)",
        )
        .bind(&id)
        .bind(org_name)
        .bind(url)
        .bind(secret)
        .bind(now_iso())
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    pub async fn list_webhooks(&self) -> AppResult<Vec<WebhookRecord>> {
        let rows = self
            .query("SELECT id, org_name, url, secret, active, created_at FROM webhooks ORDER BY created_at DESC")
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| WebhookRecord {
                id: row.get(0),
                org_name: row.get(1),
                url: row.get(2),
                secret: row.get(3),
                active: row.get::<i64, _>(4) != 0,
                created_at: row.get(5),
            })
            .collect())
    }

    /// Active webhooks for one organization plus global (`''`) hooks. `None`
    /// means the vehicle organization is unknown; only global hooks match.
    pub async fn list_webhooks_for_org(
        &self,
        org_name: Option<&str>,
    ) -> AppResult<Vec<WebhookRecord>> {
        let rows = match org_name {
            Some(org) => {
                self.query(
                    "SELECT id, org_name, url, secret, active, created_at
                     FROM webhooks
                     WHERE active = 1 AND (org_name = ?1 OR org_name = '')
                     ORDER BY created_at DESC",
                )
                .bind(org)
                .fetch_all(self.pool())
                .await?
            }
            None => {
                self.query(
                    "SELECT id, org_name, url, secret, active, created_at
                     FROM webhooks WHERE active = 1 ORDER BY created_at DESC",
                )
                .fetch_all(self.pool())
                .await?
            }
        };
        Ok(rows
            .into_iter()
            .map(|row| WebhookRecord {
                id: row.get(0),
                org_name: row.get(1),
                url: row.get(2),
                secret: row.get(3),
                active: row.get::<i64, _>(4) != 0,
                created_at: row.get(5),
            })
            .collect())
    }

    pub async fn webhook(&self, id: &str) -> AppResult<Option<WebhookRecord>> {
        let row = self
            .query(
                "SELECT id, org_name, url, secret, active, created_at FROM webhooks WHERE id = ?1",
            )
            .bind(id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| WebhookRecord {
            id: row.get(0),
            org_name: row.get(1),
            url: row.get(2),
            secret: row.get(3),
            active: row.get::<i64, _>(4) != 0,
            created_at: row.get(5),
        }))
    }

    pub async fn record_webhook_delivery(
        &self,
        webhook_id: &str,
        event: &str,
        payload: &str,
        delivered: bool,
        attempts: u8,
        last_error: Option<&str>,
    ) -> AppResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_iso();
        let status = if delivered { "delivered" } else { "failed" };
        let error = last_error.map(|error| error.chars().take(500).collect::<String>());
        self.query(
            "INSERT INTO webhook_deliveries
             (id, webhook_id, event, payload, status, attempts, last_error, created_at,
              delivered_at, next_attempt_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )
        .bind(&id)
        .bind(webhook_id)
        .bind(event)
        .bind(payload)
        .bind(status)
        .bind(i64::from(attempts))
        .bind(error)
        .bind(now.clone())
        .bind(if delivered { Some(now.clone()) } else { None })
        .bind(if delivered {
            None
        } else {
            Some((chrono::Utc::now() + chrono::Duration::seconds(60)).to_rfc3339())
        })
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    pub async fn webhook_delivery(&self, id: &str) -> AppResult<Option<WebhookDelivery>> {
        let row = self
            .query(
                "SELECT id, webhook_id, event, payload, status, attempts, last_error,
                        created_at, delivered_at
                 FROM webhook_deliveries WHERE id = ?1",
            )
            .bind(id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| WebhookDelivery {
            id: row.get(0),
            webhook_id: row.get(1),
            event: row.get(2),
            payload: row.get(3),
            status: row.get(4),
            attempts: row.get(5),
            last_error: row.get(6),
            created_at: row.get(7),
            delivered_at: row.get(8),
        }))
    }

    pub async fn list_webhook_deliveries(
        &self,
        webhook_id: &str,
        limit: i64,
    ) -> AppResult<Vec<WebhookDelivery>> {
        let rows = self
            .query(
                "SELECT id, webhook_id, event, payload, status, attempts, last_error,
                        created_at, delivered_at
                 FROM webhook_deliveries WHERE webhook_id = ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .bind(webhook_id)
            .bind(limit.clamp(1, 100))
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| WebhookDelivery {
                id: row.get(0),
                webhook_id: row.get(1),
                event: row.get(2),
                payload: row.get(3),
                status: row.get(4),
                attempts: row.get(5),
                last_error: row.get(6),
                created_at: row.get(7),
                delivered_at: row.get(8),
            })
            .collect())
    }

    pub async fn due_failed_webhook_deliveries(
        &self,
        limit: i64,
    ) -> AppResult<Vec<WebhookDelivery>> {
        let now = now_iso();
        let rows = self
            .query(
                "SELECT id, webhook_id, event, payload, status, attempts, last_error,
                        created_at, delivered_at
                 FROM webhook_deliveries
                 WHERE status = 'failed' AND replayed_at IS NULL
                   AND (next_attempt_at IS NULL OR next_attempt_at <= ?1)
                 ORDER BY created_at ASC LIMIT ?2",
            )
            .bind(now)
            .bind(limit.clamp(1, 100))
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| WebhookDelivery {
                id: row.get(0),
                webhook_id: row.get(1),
                event: row.get(2),
                payload: row.get(3),
                status: row.get(4),
                attempts: row.get(5),
                last_error: row.get(6),
                created_at: row.get(7),
                delivered_at: row.get(8),
            })
            .collect())
    }

    pub async fn mark_delivery_replayed(&self, id: &str) -> AppResult<()> {
        self.query("UPDATE webhook_deliveries SET replayed_at = ?2 WHERE id = ?1")
            .bind(id)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn delete_webhook(&self, id: &str) -> AppResult<bool> {
        let result = self
            .query("DELETE FROM webhooks WHERE id = ?1")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn webhook_org_filter_keeps_global_hooks() {
        let db = Db::in_memory().await.expect("db");
        db.create_webhook("Org-A", "https://a/hook", "s1")
            .await
            .expect("a");
        db.create_webhook("Org-B", "https://b/hook", "s2")
            .await
            .expect("b");
        db.create_webhook("", "https://global/hook", "s3")
            .await
            .expect("global");
        let a = db
            .list_webhooks_for_org(Some("Org-A"))
            .await
            .expect("a list");
        assert_eq!(a.len(), 2);
        assert!(a.iter().any(|hook| hook.org_name.is_empty()));
        let b = db
            .list_webhooks_for_org(Some("Org-B"))
            .await
            .expect("b list");
        assert_eq!(b.len(), 2);
        assert!(!b.iter().any(|hook| hook.url.contains("a/hook")));
        let all = db.list_webhooks_for_org(None).await.expect("all");
        assert_eq!(all.len(), 3);
    }

    #[tokio::test]
    async fn failed_delivery_is_recorded_for_dead_letter_review() {
        let db = Db::in_memory().await.expect("db");
        let hook = db
            .create_webhook("Org", "https://example/hook", "secret")
            .await
            .expect("hook");
        let id = db
            .record_webhook_delivery(&hook, "alert", "{\"x\":1}", false, 3, Some("HTTP 500"))
            .await
            .expect("delivery");
        assert!(!id.is_empty());
        let rows = db.list_webhook_deliveries(&hook, 10).await.expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "failed");
        assert_eq!(rows[0].attempts, 3);
        assert_eq!(rows[0].last_error.as_deref(), Some("HTTP 500"));
    }

    #[tokio::test]
    async fn failed_delivery_becomes_due_and_is_marked_replayed() {
        let db = Db::in_memory().await.expect("db");
        let hook = db
            .create_webhook("Org", "https://example/hook", "secret")
            .await
            .expect("hook");
        let delivery = db
            .record_webhook_delivery(&hook, "alert", "{}", false, 3, Some("HTTP 500"))
            .await
            .expect("delivery");
        assert!(db
            .due_failed_webhook_deliveries(10)
            .await
            .expect("due")
            .is_empty());
        db.query("UPDATE webhook_deliveries SET next_attempt_at = NULL WHERE id = ?1")
            .bind(&delivery)
            .execute(db.pool())
            .await
            .expect("due now");
        assert_eq!(
            db.due_failed_webhook_deliveries(10)
                .await
                .expect("due")
                .len(),
            1
        );
        db.mark_delivery_replayed(&delivery)
            .await
            .expect("mark replayed");
        assert!(db
            .due_failed_webhook_deliveries(10)
            .await
            .expect("due after")
            .is_empty());
    }
}
