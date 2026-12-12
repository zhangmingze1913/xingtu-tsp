//! Vehicle device shadow (desired/reported state).

use serde_json::Value;
use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone)]
pub struct DeviceShadow {
    pub vehicle_id: String,
    pub desired: Value,
    pub reported: Value,
    pub version: i64,
    pub updated_at: String,
}

impl Db {
    pub async fn device_shadow(&self, vehicle_id: &str) -> AppResult<Option<DeviceShadow>> {
        let row = self
            .query(
                "SELECT vehicle_id, desired_json, reported_json, version, updated_at
                 FROM device_shadows WHERE vehicle_id = ?1",
            )
            .bind(vehicle_id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| DeviceShadow {
            vehicle_id: row.get(0),
            desired: serde_json::from_str(&row.get::<String, _>(1)).unwrap_or(Value::Null),
            reported: serde_json::from_str(&row.get::<String, _>(2)).unwrap_or(Value::Null),
            version: row.get(3),
            updated_at: row.get(4),
        }))
    }

    pub async fn set_device_shadow(
        &self,
        vehicle_id: &str,
        desired: &Value,
        reported: &Value,
        version: i64,
    ) -> AppResult<()> {
        let desired = desired.to_string();
        let reported = reported.to_string();
        let now = now_iso();
        if self.is_mysql() {
            self.query(
                "INSERT INTO device_shadows
                 (vehicle_id, desired_json, reported_json, version, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON DUPLICATE KEY UPDATE desired_json = VALUES(desired_json),
                    reported_json = VALUES(reported_json), version = VALUES(version),
                    updated_at = VALUES(updated_at)",
            )
            .bind(vehicle_id)
            .bind(desired)
            .bind(reported)
            .bind(version)
            .bind(now)
            .execute(self.pool())
            .await?;
        } else {
            self.query(
                "INSERT INTO device_shadows
                 (vehicle_id, desired_json, reported_json, version, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(vehicle_id) DO UPDATE SET
                    desired_json = excluded.desired_json,
                    reported_json = excluded.reported_json,
                    version = excluded.version,
                    updated_at = excluded.updated_at",
            )
            .bind(vehicle_id)
            .bind(desired)
            .bind(reported)
            .bind(version)
            .bind(now)
            .execute(self.pool())
            .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn shadow_roundtrips_and_versions() {
        let db = Db::in_memory().await.expect("db");
        assert!(db.device_shadow("v").await.unwrap().is_none());
        db.set_device_shadow("v", &serde_json::json!({"ac": true}), &Value::Null, 1)
            .await
            .unwrap();
        let shadow = db.device_shadow("v").await.unwrap().unwrap();
        assert_eq!(shadow.desired["ac"], true);
        assert_eq!(shadow.version, 1);
        db.set_device_shadow(
            "v",
            &serde_json::json!({"ac": false}),
            &serde_json::json!({"ac": false}),
            2,
        )
        .await
        .unwrap();
        let shadow = db.device_shadow("v").await.unwrap().unwrap();
        assert_eq!(shadow.reported["ac"], false);
        assert_eq!(shadow.version, 2);
    }
}
