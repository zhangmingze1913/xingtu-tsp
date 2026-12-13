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
}
