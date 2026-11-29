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
