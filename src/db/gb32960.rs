//! GB/T 32960 device registry.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

impl Db {
    pub async fn set_gb32960_device(&self, vin: &str, enabled: bool, note: &str) -> AppResult<()> {
        let vin = vin.trim().to_ascii_uppercase();
        let mut tx = self.pool().begin().await?;
        self.query("DELETE FROM gb32960_devices WHERE vin = ?1")
            .bind(&vin)
            .execute(&mut tx)
            .await?;
        self.query(
            "INSERT INTO gb32960_devices (vin, enabled, note, created_at)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&vin)
        .bind(if enabled { 1i64 } else { 0i64 })
        .bind(note)
        .bind(now_iso())
        .execute(&mut tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Mark the vehicle associated with a GB/T 32960 VIN offline after a
    /// terminal logout (0x04).
    pub async fn mark_vehicle_offline_by_vin(&self, vin: &str) -> AppResult<u64> {
        let vin = vin.trim().to_ascii_uppercase();
        let sql = self.sql(
            "UPDATE vehicle_state SET status = 'offline', updated_at = ?2
             WHERE vehicle_id IN (SELECT id FROM vehicles WHERE vin = ?1)",
        );
        let result = self
            .query(&sql)
            .bind(vin)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }

    pub async fn gb32960_device_enabled(&self, vin: &str) -> AppResult<Option<bool>> {
        let vin = vin.trim().to_ascii_uppercase();
        let row = self
            .query("SELECT enabled FROM gb32960_devices WHERE vin = ?1")
            .bind(vin)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| row.get::<i64, _>(0) != 0))
    }

    pub async fn list_gb32960_devices(&self) -> AppResult<Vec<(String, bool, String)>> {
        let rows = self
            .query("SELECT vin, enabled, note FROM gb32960_devices ORDER BY vin")
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .iter()
            .map(|row| {
                (
                    row.get::<String, _>(0),
                    row.get::<i64, _>(1) != 0,
                    row.get::<String, _>(2),
                )
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn device_registry_toggles_access() {
        let db = Db::in_memory().await.expect("db");
        assert_eq!(
            db.gb32960_device_enabled("LSVAA329600000009")
                .await
                .unwrap(),
            None
        );
        db.set_gb32960_device("lsvaa329600000009", true, "fleet")
            .await
            .unwrap();
        assert_eq!(
            db.gb32960_device_enabled("LSVAA329600000009")
                .await
                .unwrap(),
            Some(true)
        );
        db.set_gb32960_device("LSVAA329600000009", false, "revoked")
            .await
            .unwrap();
        assert_eq!(
            db.gb32960_device_enabled("LSVAA329600000009")
                .await
                .unwrap(),
            Some(false)
        );
        assert_eq!(db.list_gb32960_devices().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn logout_marks_vehicle_offline() {
        use crate::models::{CreateVehicleRequest, LocationSample};
        let db = Db::in_memory().await.expect("db");
        let vehicle = db
            .create_vehicle(CreateVehicleRequest {
                vin: "LSVAA329600000010".to_string(),
                plate_no: "沪A32960".to_string(),
                model: "EV".to_string(),
                color: "white".to_string(),
                energy_type: "EV".to_string(),
                driver_name: "Driver".to_string(),
                driver_phone: "13800138003".to_string(),
                org_name: "EVOrg".to_string(),
            })
            .await
            .expect("vehicle");
        db.ingest_location(LocationSample {
            vehicle_id: vehicle.vehicle.id.clone(),
            ts: crate::util::now_iso(),
            lat: 31.23,
            lon: 121.47,
            speed: 20.0,
            heading: 90.0,
            ignition: true,
            soc: Some(50.0),
            odometer_km: None,
            source: "gb32960-test".to_string(),
            extra_json: None,
        })
        .await
        .expect("sample");
        assert!(
            db.mark_vehicle_offline_by_vin("lsvaa329600000010")
                .await
                .unwrap()
                > 0
        );
        let detail = db.get_vehicle(&vehicle.vehicle.id).await.unwrap().unwrap();
        assert_eq!(detail.state.status, "offline");
    }
}
