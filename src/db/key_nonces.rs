//! One-time nonces for digital-key commands.

use crate::{error::AppResult, util::now_iso};

use super::Db;

impl Db {
    /// Returns false when the same nonce was already used for this key.
    pub async fn use_key_nonce(&self, key_id: &str, nonce: &str) -> AppResult<bool> {
        let sql = if self.is_mysql() {
            "INSERT IGNORE INTO key_nonces (key_id, nonce, used_at) VALUES (?1, ?2, ?3)"
        } else {
            "INSERT INTO key_nonces (key_id, nonce, used_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key_id, nonce) DO NOTHING"
        };
        let result = self
            .query(sql)
            .bind(key_id)
            .bind(nonce)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn prune_key_nonces_before(&self, cutoff: &str) -> AppResult<u64> {
        let result = self
            .query("DELETE FROM key_nonces WHERE used_at < ?1")
            .bind(cutoff)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nonce_is_one_time_and_prunable() {
        let db = Db::in_memory().await.expect("db");
        assert!(db.use_key_nonce("key", "nonce-1").await.unwrap());
        assert!(!db.use_key_nonce("key", "nonce-1").await.unwrap());
        assert_eq!(
            db.prune_key_nonces_before("2999-01-01T00:00:00Z")
                .await
                .unwrap(),
            1
        );
    }
}
