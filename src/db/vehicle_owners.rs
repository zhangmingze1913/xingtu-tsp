//! Vehicle owner/driver bindings.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone, serde::Serialize)]
pub struct VehicleOwner {
    pub vehicle_id: String,
    pub user_id: String,
    pub username: String,
    pub role: String,
    pub bound_at: String,
}

impl Db {
    pub async fn bind_vehicle_owner(
        &self,
        vehicle_id: &str,
        user_id: &str,
        username: &str,
        role: &str,
    ) -> AppResult<()> {
        let sql = if self.is_mysql() {
            "INSERT IGNORE INTO vehicle_owners
             (vehicle_id, user_id, username, role, bound_at)
             VALUES (?1, ?2, ?3, ?4, ?5)"
        } else {
            "INSERT INTO vehicle_owners
             (vehicle_id, user_id, username, role, bound_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(vehicle_id, user_id) DO NOTHING"
        };
        self.query(sql)
            .bind(vehicle_id)
            .bind(user_id)
            .bind(username)
            .bind(role)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn unbind_vehicle_owner(&self, vehicle_id: &str, user_id: &str) -> AppResult<bool> {
        let result = self
            .query("DELETE FROM vehicle_owners WHERE vehicle_id = ?1 AND user_id = ?2")
            .bind(vehicle_id)
            .bind(user_id)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn list_vehicle_owners(&self, vehicle_id: &str) -> AppResult<Vec<VehicleOwner>> {
        let rows = self
            .query(
                "SELECT vehicle_id, user_id, username, role, bound_at
                 FROM vehicle_owners WHERE vehicle_id = ?1 ORDER BY bound_at, username",
            )
            .bind(vehicle_id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| VehicleOwner {
                vehicle_id: row.get(0),
                user_id: row.get(1),
                username: row.get(2),
                role: row.get(3),
                bound_at: row.get(4),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn owner_binding_is_idempotent() {
        let db = Db::in_memory().await.expect("db");
        db.bind_vehicle_owner("v1", "u1", "alice", "owner")
            .await
            .unwrap();
        db.bind_vehicle_owner("v1", "u1", "alice", "owner")
            .await
            .unwrap();
        let owners = db.list_vehicle_owners("v1").await.unwrap();
        assert_eq!(owners.len(), 1);
        assert_eq!(owners[0].username, "alice");
    }
}
