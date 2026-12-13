//! OTA jobs and device acknowledgements.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone, serde::Serialize)]
pub struct OtaJob {
    pub id: String,
    pub vehicle_id: String,
    pub org_name: String,
    pub firmware_version: String,
    pub url: String,
    pub sha256: String,
    pub status: String,
    pub created_by: String,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub async fn create_ota_job(
        &self,
        id: &str,
        vehicle_id: &str,
        org_name: &str,
        firmware_version: &str,
        url: &str,
        sha256: &str,
        created_by: &str,
    ) -> AppResult<()> {
        self.query(
            "INSERT INTO ota_jobs
             (id, vehicle_id, org_name, firmware_version, url, sha256, status,
              created_by, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?8)",
        )
        .bind(id)
        .bind(vehicle_id)
        .bind(org_name)
        .bind(firmware_version)
        .bind(url)
        .bind(sha256)
        .bind(created_by)
        .bind(now_iso())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn ota_job(&self, id: &str) -> AppResult<Option<OtaJob>> {
        let row = self
            .query(
                "SELECT id, vehicle_id, org_name, firmware_version, url, sha256, status,
                        created_by, error, created_at, updated_at, completed_at
                 FROM ota_jobs WHERE id = ?1",
            )
            .bind(id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(map_job))
    }

    pub async fn list_ota_jobs(&self, vehicle_id: &str) -> AppResult<Vec<OtaJob>> {
        let rows = self
            .query(
                "SELECT id, vehicle_id, org_name, firmware_version, url, sha256, status,
                        created_by, error, created_at, updated_at, completed_at
                 FROM ota_jobs WHERE vehicle_id = ?1 ORDER BY created_at DESC",
            )
            .bind(vehicle_id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows.into_iter().map(map_job).collect())
    }

    pub async fn update_ota_status(
        &self,
        id: &str,
        vehicle_id: &str,
        status: &str,
        error: Option<&str>,
    ) -> AppResult<bool> {
        let now = now_iso();
        let completed = matches!(status, "installed" | "failed");
        let result = self
            .query(
                "UPDATE ota_jobs
                 SET status = ?3, error = ?4, updated_at = ?5,
                     completed_at = CASE WHEN ?6 THEN ?5 ELSE completed_at END
                 WHERE id = ?1 AND vehicle_id = ?2",
            )
            .bind(id)
            .bind(vehicle_id)
            .bind(status)
            .bind(error)
            .bind(now)
            .bind(completed)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

pub(super) fn map_job(row: sqlx::any::AnyRow) -> OtaJob {
    OtaJob {
        id: row.get(0),
        vehicle_id: row.get(1),
        org_name: row.get(2),
        firmware_version: row.get(3),
        url: row.get(4),
        sha256: row.get(5),
        status: row.get(6),
        created_by: row.get(7),
        error: row.get(8),
        created_at: row.get(9),
        updated_at: row.get(10),
        completed_at: row.get(11),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ota_status_is_scoped_to_vehicle() {
        let db = Db::in_memory().await.expect("db");
        db.create_ota_job(
            "job",
            "v1",
            "Org",
            "1.2.3",
            "https://x/fw",
            &"a".repeat(64),
            "admin",
        )
        .await
        .unwrap();
        assert!(!db
            .update_ota_status("job", "v2", "installed", None)
            .await
            .unwrap());
        assert!(db
            .update_ota_status("job", "v1", "installed", None)
            .await
            .unwrap());
        let job = db.ota_job("job").await.unwrap().unwrap();
        assert_eq!(job.status, "installed");
        assert!(job.completed_at.is_some());
        assert_eq!(db.list_ota_jobs("v1").await.unwrap().len(), 1);
    }
}
