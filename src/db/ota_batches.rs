//! OTA batches across multiple vehicles.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone, serde::Serialize)]
pub struct OtaBatch {
    pub id: String,
    pub org_name: String,
    pub firmware_version: String,
    pub url: String,
    pub sha256: String,
    pub created_by: String,
    pub created_at: String,
    pub approval_status: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct OtaBatchItem {
    pub vehicle_id: String,
    pub job_id: String,
}

impl Db {
    #[allow(clippy::too_many_arguments)]
    pub async fn create_ota_batch(
        &self,
        id: &str,
        org_name: &str,
        firmware_version: &str,
        url: &str,
        sha256: &str,
        created_by: &str,
    ) -> AppResult<()> {
        self.query(
            "INSERT INTO ota_batches
             (id, org_name, firmware_version, url, sha256, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(id)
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

    /// Create the batch, one job per vehicle, and the links atomically.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_ota_batch_with_jobs(
        &self,
        batch_id: &str,
        org_name: &str,
        firmware_version: &str,
        url: &str,
        sha256: &str,
        created_by: &str,
        vehicle_ids: &[String],
        approval_status: &str,
        job_status: &str,
    ) -> AppResult<Vec<(String, String)>> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        self.query(
            "INSERT INTO ota_batches
             (id, org_name, firmware_version, url, sha256, created_by, created_at, approval_status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(batch_id)
        .bind(org_name)
        .bind(firmware_version)
        .bind(url)
        .bind(sha256)
        .bind(created_by)
        .bind(&now)
        .bind(approval_status)
        .execute(&mut tx)
        .await?;
        let mut created = Vec::with_capacity(vehicle_ids.len());
        for vehicle_id in vehicle_ids {
            let job_id = uuid::Uuid::new_v4().to_string();
            self.query(
                "INSERT INTO ota_jobs
                 (id, vehicle_id, org_name, firmware_version, url, sha256, status,
                  created_by, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            )
            .bind(&job_id)
            .bind(vehicle_id)
            .bind(org_name)
            .bind(firmware_version)
            .bind(url)
            .bind(sha256)
            .bind(job_status)
            .bind(created_by)
            .bind(&now)
            .execute(&mut tx)
            .await?;
            self.query(
                "INSERT INTO ota_batch_items (batch_id, vehicle_id, job_id)
                 VALUES (?1, ?2, ?3)",
            )
            .bind(batch_id)
            .bind(vehicle_id)
            .bind(&job_id)
            .execute(&mut tx)
            .await?;
            created.push((vehicle_id.clone(), job_id));
        }
        tx.commit().await?;
        Ok(created)
    }

    pub async fn add_ota_batch_item(
        &self,
        batch_id: &str,
        vehicle_id: &str,
        job_id: &str,
    ) -> AppResult<()> {
        self.query(
            "INSERT INTO ota_batch_items (batch_id, vehicle_id, job_id)
             VALUES (?1, ?2, ?3)",
        )
        .bind(batch_id)
        .bind(vehicle_id)
        .bind(job_id)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn ota_batch(&self, id: &str) -> AppResult<Option<OtaBatch>> {
        let row = self
            .query(
                "SELECT id, org_name, firmware_version, url, sha256, created_by, created_at, approval_status
                 FROM ota_batches WHERE id = ?1",
            )
            .bind(id)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(map_batch))
    }

    pub async fn list_ota_batches(&self, org: &str) -> AppResult<Vec<OtaBatch>> {
        let rows = self
            .query(
                "SELECT id, org_name, firmware_version, url, sha256, created_by, created_at, approval_status
                 FROM ota_batches WHERE (?1 = '*' OR org_name = ?1)
                 ORDER BY created_at DESC",
            )
            .bind(org)
            .fetch_all(self.pool())
            .await?;
        Ok(rows.into_iter().map(map_batch).collect())
    }

    pub async fn pause_ota_batch_jobs(&self, batch_id: &str) -> AppResult<u64> {
        let result = self
            .query(
                "UPDATE ota_jobs SET status = 'paused', updated_at = ?2
                 WHERE status = 'pending'
                   AND id IN (SELECT job_id FROM ota_batch_items WHERE batch_id = ?1)",
            )
            .bind(batch_id)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }

    pub async fn resume_ota_batch_jobs(&self, batch_id: &str) -> AppResult<u64> {
        let result = self
            .query(
                "UPDATE ota_jobs SET status = 'pending', updated_at = ?2
                 WHERE status = 'paused'
                   AND id IN (SELECT job_id FROM ota_batch_items WHERE batch_id = ?1)",
            )
            .bind(batch_id)
            .bind(now_iso())
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }

    /// Release `percent` of pending jobs, pause the rest. Returns (released, paused).
    pub async fn gray_ota_batch_jobs(&self, batch_id: &str, percent: u8) -> AppResult<(u64, u64)> {
        let percent = percent.clamp(1, 100) as u64;
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let rows = self
            .query(
                "SELECT j.id
                 FROM ota_batch_items i
                 JOIN ota_jobs j ON j.id = i.job_id
                 WHERE i.batch_id = ?1 AND j.status = 'pending'
                 ORDER BY i.vehicle_id",
            )
            .bind(batch_id)
            .fetch_all(&mut tx)
            .await?;
        let total = rows.len() as u64;
        let release = (total * percent).div_ceil(100).max(1).min(total);
        for (index, row) in rows.iter().enumerate() {
            if (index as u64) < release {
                continue;
            }
            let job_id: String = row.get(0);
            self.query(
                "UPDATE ota_jobs SET status = 'paused', updated_at = ?2
                 WHERE id = ?1 AND status = 'pending'",
            )
            .bind(&job_id)
            .bind(&now)
            .execute(&mut tx)
            .await?;
        }
        tx.commit().await?;
        Ok((release, total - release))
    }

    pub async fn approve_ota_batch(&self, batch_id: &str) -> AppResult<bool> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let updated = self
            .query(
                "UPDATE ota_batches SET approval_status = 'approved'
                 WHERE id = ?1 AND approval_status = 'pending'",
            )
            .bind(batch_id)
            .execute(&mut tx)
            .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Ok(false);
        }
        self.query(
            "UPDATE ota_jobs SET status = 'pending', updated_at = ?2
             WHERE status = 'paused'
               AND id IN (SELECT job_id FROM ota_batch_items WHERE batch_id = ?1)",
        )
        .bind(batch_id)
        .bind(&now)
        .execute(&mut tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn reject_ota_batch(&self, batch_id: &str) -> AppResult<bool> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let updated = self
            .query(
                "UPDATE ota_batches SET approval_status = 'rejected'
                 WHERE id = ?1 AND approval_status = 'pending'",
            )
            .bind(batch_id)
            .execute(&mut tx)
            .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Ok(false);
        }
        self.query(
            "UPDATE ota_jobs
             SET status = 'cancelled', updated_at = ?2, completed_at = ?2
             WHERE status IN ('pending', 'paused')
               AND id IN (SELECT job_id FROM ota_batch_items WHERE batch_id = ?1)",
        )
        .bind(batch_id)
        .bind(&now)
        .execute(&mut tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Release only jobs whose vehicle model matches, pause the rest.
    pub async fn gray_ota_batch_jobs_by_model(
        &self,
        batch_id: &str,
        model: &str,
    ) -> AppResult<(u64, u64)> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let rows = self
            .query(
                "SELECT j.id, v.model
                 FROM ota_batch_items i
                 JOIN ota_jobs j ON j.id = i.job_id
                 JOIN vehicles v ON v.id = j.vehicle_id
                 WHERE i.batch_id = ?1 AND j.status = 'pending'
                 ORDER BY i.vehicle_id",
            )
            .bind(batch_id)
            .fetch_all(&mut tx)
            .await?;
        let mut released = 0u64;
        let mut paused = 0u64;
        for row in &rows {
            let job_id: String = row.get(0);
            let vehicle_model: String = row.get(1);
            if vehicle_model == model {
                released += 1;
                continue;
            }
            self.query(
                "UPDATE ota_jobs SET status = 'paused', updated_at = ?2
                 WHERE id = ?1 AND status = 'pending'",
            )
            .bind(&job_id)
            .bind(&now)
            .execute(&mut tx)
            .await?;
            paused += 1;
        }
        tx.commit().await?;
        Ok((released, paused))
    }

    pub async fn cancel_ota_batch_jobs(&self, batch_id: &str) -> AppResult<u64> {
        let now = now_iso();
        let result = self
            .query(
                "UPDATE ota_jobs
                 SET status = 'cancelled', updated_at = ?2, completed_at = ?2
                 WHERE status IN ('pending', 'paused', 'downloading')
                   AND id IN (SELECT job_id FROM ota_batch_items WHERE batch_id = ?1)",
            )
            .bind(batch_id)
            .bind(&now)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }

    /// Roll each vehicle in the batch back to its most recent installed version.
    pub async fn rollback_ota_batch_jobs(&self, batch_id: &str) -> AppResult<(u64, u64)> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let rows = self
            .query(
                "SELECT i.vehicle_id, j.id, j.created_at, j.org_name
                 FROM ota_batch_items i
                 JOIN ota_jobs j ON j.id = i.job_id
                 WHERE i.batch_id = ?1
                 ORDER BY i.vehicle_id",
            )
            .bind(batch_id)
            .fetch_all(&mut tx)
            .await?;
        let mut rolled = 0u64;
        let mut skipped = 0u64;
        for row in &rows {
            let vehicle_id: String = row.get(0);
            let current_job: String = row.get(1);
            let current_created: String = row.get(2);
            let org_name: String = row.get(3);
            let previous = self
                .query(
                    "SELECT firmware_version, url, sha256
                     FROM ota_jobs
                     WHERE vehicle_id = ?1 AND status = 'installed'
                       AND id <> ?2 AND created_at <= ?3
                     ORDER BY created_at DESC LIMIT 1",
                )
                .bind(&vehicle_id)
                .bind(&current_job)
                .bind(&current_created)
                .fetch_optional(&mut tx)
                .await?;
            let Some(previous) = previous else {
                skipped += 1;
                continue;
            };
            let version: String = previous.get(0);
            let url: String = previous.get(1);
            let sha256: String = previous.get(2);
            let job_id = uuid::Uuid::new_v4().to_string();
            self.query(
                "INSERT INTO ota_jobs
                 (id, vehicle_id, org_name, firmware_version, url, sha256, status,
                  created_by, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', 'rollback', ?7, ?7)",
            )
            .bind(&job_id)
            .bind(&vehicle_id)
            .bind(&org_name)
            .bind(&version)
            .bind(&url)
            .bind(&sha256)
            .bind(&now)
            .execute(&mut tx)
            .await?;
            self.query(
                "UPDATE ota_batch_items SET job_id = ?3
                 WHERE batch_id = ?1 AND vehicle_id = ?2",
            )
            .bind(batch_id)
            .bind(&vehicle_id)
            .bind(&job_id)
            .execute(&mut tx)
            .await?;
            rolled += 1;
        }
        tx.commit().await?;
        Ok((rolled, skipped))
    }

    pub async fn retry_failed_ota_batch_jobs(&self, batch_id: &str) -> AppResult<u64> {
        let now = now_iso();
        let mut tx = self.pool().begin().await?;
        let rows = self
            .query(
                "SELECT i.vehicle_id, j.org_name, j.firmware_version, j.url, j.sha256, j.created_by
                 FROM ota_batch_items i
                 JOIN ota_jobs j ON j.id = i.job_id
                 WHERE i.batch_id = ?1 AND j.status = 'failed'
                 ORDER BY i.vehicle_id",
            )
            .bind(batch_id)
            .fetch_all(&mut tx)
            .await?;
        for row in &rows {
            let vehicle_id: String = row.get(0);
            let org_name: String = row.get(1);
            let version: String = row.get(2);
            let url: String = row.get(3);
            let sha256: String = row.get(4);
            let created_by: String = row.get(5);
            let job_id = uuid::Uuid::new_v4().to_string();
            self.query(
                "INSERT INTO ota_jobs
                 (id, vehicle_id, org_name, firmware_version, url, sha256, status,
                  created_by, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?8)",
            )
            .bind(&job_id)
            .bind(&vehicle_id)
            .bind(&org_name)
            .bind(&version)
            .bind(&url)
            .bind(&sha256)
            .bind(&created_by)
            .bind(&now)
            .execute(&mut tx)
            .await?;
            self.query(
                "UPDATE ota_batch_items SET job_id = ?3
                 WHERE batch_id = ?1 AND vehicle_id = ?2",
            )
            .bind(batch_id)
            .bind(&vehicle_id)
            .bind(&job_id)
            .execute(&mut tx)
            .await?;
        }
        tx.commit().await?;
        Ok(rows.len() as u64)
    }

    pub async fn ota_batch_jobs(
        &self,
        batch_id: &str,
    ) -> AppResult<Vec<(String, super::ota::OtaJob)>> {
        let rows = self
            .query(
                "SELECT j.id, j.vehicle_id, j.org_name, j.firmware_version, j.url, j.sha256,
                        j.status, j.created_by, j.error, j.created_at, j.updated_at, j.completed_at,
                        i.vehicle_id
                 FROM ota_batch_items i
                 JOIN ota_jobs j ON j.id = i.job_id
                 WHERE i.batch_id = ?1
                 ORDER BY i.vehicle_id",
            )
            .bind(batch_id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get(12), super::ota::map_job(row)))
            .collect())
    }

    pub async fn ota_batch_items(&self, batch_id: &str) -> AppResult<Vec<OtaBatchItem>> {
        let rows = self
            .query(
                "SELECT vehicle_id, job_id FROM ota_batch_items WHERE batch_id = ?1
                 ORDER BY vehicle_id",
            )
            .bind(batch_id)
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| OtaBatchItem {
                vehicle_id: row.get(0),
                job_id: row.get(1),
            })
            .collect())
    }
}

fn map_batch(row: sqlx::any::AnyRow) -> OtaBatch {
    OtaBatch {
        id: row.get(0),
        org_name: row.get(1),
        firmware_version: row.get(2),
        url: row.get(3),
        sha256: row.get(4),
        created_by: row.get(5),
        created_at: row.get(6),
        approval_status: row.get(7),
    }
}
