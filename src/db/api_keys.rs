//! Database-backed API keys.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone)]
pub struct ApiKeyRecord {
    pub id: String,
    pub org_name: String,
    pub name: String,
    pub prefix: String,
    pub role: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct OrgApiUsage {
    pub org_name: String,
    pub day: String,
    pub requests: i64,
}

impl Db {
    pub async fn record_api_key_use(&self, id: &str) -> AppResult<()> {
        let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
        if self.is_mysql() {
            self.query(
                "INSERT INTO api_key_usage (api_key_id, day, requests)
                 VALUES (?1, ?2, 1)
                 ON DUPLICATE KEY UPDATE requests = requests + 1",
            )
            .bind(id)
            .bind(day)
            .execute(self.pool())
            .await?;
        } else {
            self.query(
                "INSERT INTO api_key_usage (api_key_id, day, requests)
                 VALUES (?1, ?2, 1)
                 ON CONFLICT(api_key_id, day) DO UPDATE SET requests = api_key_usage.requests + 1",
            )
            .bind(id)
            .bind(day)
            .execute(self.pool())
            .await?;
        }
        Ok(())
    }

    pub async fn org_api_usage(&self) -> AppResult<Vec<OrgApiUsage>> {
        let rows = self
            .query(
                "SELECT k.org_name, u.day, SUM(u.requests)
                 FROM api_key_usage u
                 JOIN api_keys k ON k.id = u.api_key_id
                 GROUP BY k.org_name, u.day
                 ORDER BY u.day DESC, k.org_name
                 LIMIT 500",
            )
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| OrgApiUsage {
                org_name: row.get(0),
                day: row.get(1),
                requests: row.get(2),
            })
            .collect())
    }

    pub async fn api_key_requests_today(&self, id: &str) -> AppResult<i64> {
        let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let row = self
            .query(
                "SELECT requests FROM api_key_usage
                 WHERE api_key_id = ?1 AND day = ?2",
            )
            .bind(id)
            .bind(day)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| row.get(0)).unwrap_or(0))
    }

    pub async fn list_api_key_usage(&self, id: &str) -> AppResult<Vec<(String, i64)>> {
        let rows = self
            .query(
                "SELECT day, requests FROM api_key_usage
                 WHERE api_key_id = ?1 ORDER BY day DESC LIMIT 90",
            )
            .bind(id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect())
    }

    pub async fn count_api_keys_for_org(&self, org_name: &str) -> AppResult<i64> {
        let row = self
            .query(
                "SELECT COUNT(*) FROM api_keys
                 WHERE org_name = ?1 AND revoked_at IS NULL",
            )
            .bind(org_name)
            .fetch_one(self.pool())
            .await?;
        Ok(row.get(0))
    }

    pub async fn create_api_key(
        &self,
        org_name: &str,
        name: &str,
        key_hash: &str,
        prefix: &str,
        role: &str,
    ) -> AppResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        self.query(
            "INSERT INTO api_keys
             (id, org_name, name, key_hash, prefix, role, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(&id)
        .bind(org_name)
        .bind(name)
        .bind(key_hash)
        .bind(prefix)
        .bind(role)
        .bind(now_iso())
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    pub async fn find_api_key_by_hash(&self, key_hash: &str) -> AppResult<Option<ApiKeyRecord>> {
        let row = self
            .query(
                "SELECT id, org_name, name, prefix, role, created_at, last_used_at, revoked_at
                 FROM api_keys WHERE key_hash = ?1",
            )
            .bind(key_hash)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| ApiKeyRecord {
            id: row.get(0),
            org_name: row.get(1),
            name: row.get(2),
            prefix: row.get(3),
            role: row.get(4),
            created_at: row.get(5),
            last_used_at: row.get(6),
            revoked_at: row.get(7),
        }))
    }

    pub async fn list_api_keys(&self) -> AppResult<Vec<ApiKeyRecord>> {
        let rows = self
            .query(
                "SELECT id, org_name, name, prefix, role, created_at, last_used_at, revoked_at
                 FROM api_keys ORDER BY created_at DESC",
            )
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| ApiKeyRecord {
                id: row.get(0),
                org_name: row.get(1),
                name: row.get(2),
                prefix: row.get(3),
                role: row.get(4),
                created_at: row.get(5),
                last_used_at: row.get(6),
                revoked_at: row.get(7),
            })
            .collect())
    }

    pub async fn touch_api_key(&self, id: &str) -> AppResult<()> {
        self.query("UPDATE api_keys SET last_used_at = ?2 WHERE id = ?1")
            .bind(id)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn rotate_api_key(&self, id: &str, key_hash: &str, prefix: &str) -> AppResult<bool> {
        let result = self
            .query(
                "UPDATE api_keys
                 SET key_hash = ?2, prefix = ?3, last_used_at = NULL, revoked_at = NULL
                 WHERE id = ?1 AND revoked_at IS NULL",
            )
            .bind(id)
            .bind(key_hash)
            .bind(prefix)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn revoke_api_key(&self, id: &str) -> AppResult<bool> {
        let result = self
            .query("UPDATE api_keys SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL")
            .bind(id)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn api_key_lifecycle_is_persisted() {
        let db = Db::in_memory().await.expect("db");
        let id = db
            .create_api_key("Org", "ci", "hash", "tsp_abc", "viewer")
            .await
            .expect("create");
        let key = db
            .find_api_key_by_hash("hash")
            .await
            .expect("find")
            .expect("key");
        assert_eq!(key.id, id);
        assert_eq!(key.role, "viewer");
        db.touch_api_key(&id).await.expect("touch");
        assert!(db.revoke_api_key(&id).await.expect("revoke"));
        assert!(!db.revoke_api_key(&id).await.expect("revoke twice"));
        let keys = db.list_api_keys().await.expect("list");
        assert_eq!(keys.len(), 1);
        assert!(keys[0].revoked_at.is_some());
        assert!(keys[0].last_used_at.is_some());
    }

    #[tokio::test]
    async fn api_key_usage_accumulates_daily() {
        let db = Db::in_memory().await.expect("db");
        let id = db
            .create_api_key("Org", "metered", "hash", "tsp_xyz", "viewer")
            .await
            .expect("create");
        db.record_api_key_use(&id).await.expect("use 1");
        db.record_api_key_use(&id).await.expect("use 2");
        let usage = db.list_api_key_usage(&id).await.expect("usage");
        assert_eq!(usage.len(), 1);
        assert_eq!(usage[0].1, 2);
    }
}
