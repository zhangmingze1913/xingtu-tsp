//! Digital vehicle keys for remote-command authorization.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone)]
pub struct VehicleKey {
    pub id: String,
    pub vehicle_id: String,
    pub org_name: String,
    pub subject_type: String,
    pub subject_name: String,
    pub permissions: String,
    pub key_hash: String,
    pub valid_from: String,
    pub valid_until: String,
    pub revoked_at: Option<String>,
}

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub async fn create_vehicle_key(
        &self,
        id: &str,
        vehicle_id: &str,
        org_name: &str,
        subject_type: &str,
        subject_name: &str,
        permissions: &str,
        key_hash: &str,
        valid_from: &str,
        valid_until: &str,
        created_by: &str,
    ) -> AppResult<()> {
        self.query(
            "INSERT INTO vehicle_keys
             (id, vehicle_id, org_name, subject_type, subject_name, permissions,
              key_hash, valid_from, valid_until, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(id)
        .bind(vehicle_id)
        .bind(org_name)
        .bind(subject_type)
        .bind(subject_name)
        .bind(permissions)
        .bind(key_hash)
        .bind(valid_from)
        .bind(valid_until)
        .bind(created_by)
        .bind(now_iso())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn list_vehicle_keys(&self, vehicle_id: &str) -> AppResult<Vec<VehicleKey>> {
        let rows = self
            .query(
                "SELECT id, vehicle_id, org_name, subject_type, subject_name, permissions,
                        key_hash, valid_from, valid_until, revoked_at
                 FROM vehicle_keys WHERE vehicle_id = ?1 ORDER BY created_at DESC",
            )
            .bind(vehicle_id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows.into_iter().map(map_key).collect())
    }

    pub async fn vehicle_key_by_hash(&self, key_hash: &str) -> AppResult<Option<VehicleKey>> {
        let row = self
            .query(
                "SELECT id, vehicle_id, org_name, subject_type, subject_name, permissions,
                        key_hash, valid_from, valid_until, revoked_at
                 FROM vehicle_keys WHERE key_hash = ?1",
            )
            .bind(key_hash)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(map_key))
    }

    pub async fn vehicle_key(
        &self,
        vehicle_id: &str,
        key_id: &str,
    ) -> AppResult<Option<VehicleKey>> {
        let row = self
            .query(
                "SELECT id, vehicle_id, org_name, subject_type, subject_name, permissions,
                        key_hash, valid_from, valid_until, revoked_at
                 FROM vehicle_keys WHERE vehicle_id = ?1 AND id = ?2",
            )
            .bind(vehicle_id)
            .bind(key_id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(map_key))
    }

    pub async fn renew_vehicle_key(
        &self,
        vehicle_id: &str,
        key_id: &str,
        valid_until: &str,
    ) -> AppResult<bool> {
        let result = self
            .query(
                "UPDATE vehicle_keys SET valid_until = ?3
                 WHERE vehicle_id = ?1 AND id = ?2 AND revoked_at IS NULL
                   AND valid_until < ?3",
            )
            .bind(vehicle_id)
            .bind(key_id)
            .bind(valid_until)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Issue a new key and revoke the old one in one transaction.
    #[allow(clippy::too_many_arguments)]
    pub async fn rotate_vehicle_key(
        &self,
        vehicle_id: &str,
        old_key_id: &str,
        new_key_id: &str,
        new_key_hash: &str,
        permissions: &str,
        valid_from: &str,
        valid_until: &str,
        created_by: &str,
    ) -> AppResult<bool> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let old = self
            .query(
                "SELECT org_name, subject_type, subject_name
                 FROM vehicle_keys
                 WHERE vehicle_id = ?1 AND id = ?2 AND revoked_at IS NULL",
            )
            .bind(vehicle_id)
            .bind(old_key_id)
            .fetch_optional(&mut tx)
            .await?;
        let Some(old) = old else {
            tx.rollback().await?;
            return Ok(false);
        };
        let org_name: String = old.get(0);
        let subject_type: String = old.get(1);
        let subject_name: String = old.get(2);
        self.query(
            "INSERT INTO vehicle_keys
             (id, vehicle_id, org_name, subject_type, subject_name, permissions,
              key_hash, valid_from, valid_until, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(new_key_id)
        .bind(vehicle_id)
        .bind(&org_name)
        .bind(&subject_type)
        .bind(&subject_name)
        .bind(permissions)
        .bind(new_key_hash)
        .bind(valid_from)
        .bind(valid_until)
        .bind(created_by)
        .bind(&now)
        .execute(&mut tx)
        .await?;
        self.query(
            "UPDATE vehicle_keys SET revoked_at = ?3
             WHERE vehicle_id = ?1 AND id = ?2 AND revoked_at IS NULL",
        )
        .bind(vehicle_id)
        .bind(old_key_id)
        .bind(&now)
        .execute(&mut tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn revoke_vehicle_key(&self, vehicle_id: &str, key_id: &str) -> AppResult<bool> {
        let result = self
            .query(
                "UPDATE vehicle_keys SET revoked_at = ?3
                 WHERE vehicle_id = ?1 AND id = ?2 AND revoked_at IS NULL",
            )
            .bind(vehicle_id)
            .bind(key_id)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

fn map_key(row: sqlx::any::AnyRow) -> VehicleKey {
    VehicleKey {
        id: row.get(0),
        vehicle_id: row.get(1),
        org_name: row.get(2),
        subject_type: row.get(3),
        subject_name: row.get(4),
        permissions: row.get(5),
        key_hash: row.get(6),
        valid_from: row.get(7),
        valid_until: row.get(8),
        revoked_at: row.get(9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn key_is_bound_to_vehicle_and_revocable() {
        let db = Db::in_memory().await.expect("db");
        db.create_vehicle_key(
            "key-1",
            "veh-1",
            "Org",
            "owner",
            "Alice",
            "lock,unlock",
            "hash",
            "2000-01-01T00:00:00Z",
            "2999-01-01T00:00:00Z",
            "admin",
        )
        .await
        .expect("create");
        let key = db.vehicle_key_by_hash("hash").await.unwrap().unwrap();
        assert_eq!(key.vehicle_id, "veh-1");
        assert_eq!(key.permissions, "lock,unlock");
        assert!(db.revoke_vehicle_key("veh-1", "key-1").await.unwrap());
        assert!(!db.revoke_vehicle_key("veh-1", "key-1").await.unwrap());
        assert!(db
            .vehicle_key_by_hash("hash")
            .await
            .unwrap()
            .unwrap()
            .revoked_at
            .is_some());
    }
}
