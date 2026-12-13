//! Vehicle activation state machine (pending -> active).

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone)]
pub struct VehicleActivation {
    pub vehicle_id: String,
    pub org_name: String,
    pub status: String,
    pub code_hash: Option<String>,
    pub code_expires_at: Option<String>,
    pub activated_by: Option<String>,
    pub activated_at: Option<String>,
}

impl Db {
    pub async fn vehicle_activation(
        &self,
        vehicle_id: &str,
    ) -> AppResult<Option<VehicleActivation>> {
        let row = self
            .query(
                "SELECT vehicle_id, org_name, status, code_hash, code_expires_at,
                        activated_by, activated_at
                 FROM vehicle_activation WHERE vehicle_id = ?1",
            )
            .bind(vehicle_id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| VehicleActivation {
            vehicle_id: row.get(0),
            org_name: row.get(1),
            status: row.get(2),
            code_hash: row.get(3),
            code_expires_at: row.get(4),
            activated_by: row.get(5),
            activated_at: row.get(6),
        }))
    }

    pub async fn activation_failure_count(&self, vehicle_id: &str, since: &str) -> AppResult<i64> {
        let row = self
            .query(
                "SELECT COUNT(*) FROM audit_logs
                 WHERE action = 'vehicle.activation.failed' AND target = ?1 AND created_at >= ?2",
            )
            .bind(vehicle_id)
            .bind(since)
            .fetch_one(self.pool())
            .await?;
        Ok(row.get(0))
    }
    pub async fn issue_vehicle_activation(
        &self,
        vehicle_id: &str,
        org_name: &str,
        code_hash: &str,
        code_expires_at: &str,
    ) -> AppResult<()> {
        let mut tx = self.pool().begin().await?;
        self.query("DELETE FROM vehicle_activation WHERE vehicle_id = ?1")
            .bind(vehicle_id)
            .execute(&mut tx)
            .await?;
        self.query(
            "INSERT INTO vehicle_activation
             (vehicle_id, org_name, status, code_hash, code_expires_at, created_at, updated_at)
             VALUES (?1, ?2, 'pending', ?3, ?4, ?5, ?5)",
        )
        .bind(vehicle_id)
        .bind(org_name)
        .bind(code_hash)
        .bind(code_expires_at)
        .bind(now_iso())
        .execute(&mut tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn activate_vehicle(&self, vehicle_id: &str, activated_by: &str) -> AppResult<bool> {
        let result = self
            .query(
                "UPDATE vehicle_activation
                 SET status = 'active', activated_by = ?2, activated_at = ?3,
                     code_expires_at = NULL, updated_at = ?3
                 WHERE vehicle_id = ?1 AND status = 'pending'",
            )
            .bind(vehicle_id)
            .bind(activated_by)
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
    async fn activation_state_moves_pending_to_active() {
        let db = Db::in_memory().await.expect("db");
        db.issue_vehicle_activation("veh-1", "Org", "hash", "2999-01-01T00:00:00Z")
            .await
            .expect("issue");
        let pending = db.vehicle_activation("veh-1").await.unwrap().unwrap();
        assert_eq!(pending.status, "pending");
        assert!(db.activate_vehicle("veh-1", "admin").await.unwrap());
        let active = db.vehicle_activation("veh-1").await.unwrap().unwrap();
        assert_eq!(active.status, "active");
        assert_eq!(active.activated_by.as_deref(), Some("admin"));
        assert!(!db.activate_vehicle("veh-1", "admin").await.unwrap());
    }
}
