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

impl Db {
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
}
