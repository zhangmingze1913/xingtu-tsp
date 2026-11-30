//! Persisted inbound JT/T 809 business envelopes.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

impl Db {
    pub async fn record_jt809_inbound(
        &self,
        msg_id: u16,
        sub_type: u16,
        body: &str,
    ) -> AppResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        self.query(
            "INSERT INTO jt809_inbound_messages (id, msg_id, sub_type, body, received_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(&id)
        .bind(i64::from(msg_id))
        .bind(i64::from(sub_type))
        .bind(body)
        .bind(now_iso())
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    pub async fn count_jt809_inbound(&self) -> AppResult<i64> {
        let row = self
            .query("SELECT COUNT(*) FROM jt809_inbound_messages")
            .fetch_one(self.pool())
            .await?;
        Ok(row.get(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn inbound_envelope_is_persisted() {
        let db = Db::in_memory().await.expect("db");
        let id = db
            .record_jt809_inbound(0x1200, 0x1202, "{}")
            .await
            .expect("record");
        assert!(!id.is_empty());
        assert_eq!(db.count_jt809_inbound().await.expect("count"), 1);
    }
}
