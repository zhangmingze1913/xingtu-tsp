//! Schema bootstrap and versioned migrations.

use std::borrow::Cow;

use sqlx::Row;

use crate::error::AppResult;

use super::schema::{MYSQL_SCHEMA, POSTGRES_SCHEMA, SQLITE_SCHEMA};
use super::sql::split_sql_statements;
use super::{Backend, Db};

const SCHEMA_LOCK_ID: i64 = 8_120_261_116;

impl Db {
    pub(crate) async fn initialize(&self) -> AppResult<()> {
        let schema = match self.backend {
            Backend::Sqlite => Cow::Borrowed(SQLITE_SCHEMA),
            Backend::Postgres if self.kingbase => {
                // LEVEL is reserved in KingbaseES.
                Cow::Owned(POSTGRES_SCHEMA.replace("level TEXT", "\"level\" TEXT"))
            }
            Backend::Postgres => Cow::Borrowed(POSTGRES_SCHEMA),
            Backend::Mysql => Cow::Borrowed(MYSQL_SCHEMA),
        };
        match self.backend {
            Backend::Sqlite => {
                sqlx::raw_sql(&schema).execute(&self.pool).await?;
            }
            Backend::Postgres => {
                // Concurrent replicas must not race on CREATE TABLE. Take a
                // transaction-scoped advisory lock so DDL is serialized.
                let mut tx = self.pool.begin().await?;
                if let Err(error) = sqlx::query("SELECT pg_advisory_xact_lock($1)")
                    .bind(SCHEMA_LOCK_ID)
                    .execute(&mut *tx)
                    .await
                {
                    if self.kingbase {
                        tracing::warn!(%error, "Kingbase advisory lock unavailable; continuing DDL without it");
                    } else {
                        return Err(error.into());
                    }
                }
                sqlx::raw_sql(&schema).execute(&mut *tx).await?;
                tx.commit().await?;
            }
            Backend::Mysql => {
                // MySQL's prepared-statement protocol rejects multi-statement
                // SQL, so run each DDL statement on its own. `CREATE TABLE IF
                // NOT EXISTS` keeps bootstrap idempotent.
                let mut connection = self.pool.acquire().await?;
                for statement in split_sql_statements(&schema) {
                    if let Err(error) = sqlx::query(statement).execute(&mut *connection).await {
                        let text = error.to_string().to_ascii_lowercase();
                        if text.contains("duplicate key name") || text.contains("1061") {
                            tracing::warn!(%error, "MySQL index already exists; continuing bootstrap");
                        } else {
                            return Err(error.into());
                        }
                    }
                }
            }
        }
        self.ensure_migration_table().await?;
        self.query(
            "INSERT INTO schema_migrations (version, applied_at)
             SELECT ?1, ?2
             WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE version = ?1)",
        )
        .bind("0001_baseline")
        .bind(crate::util::now_iso())
        .execute(self.pool())
        .await?;
        self.apply_migration(
            "0002_users_org_scope",
            "ALTER TABLE users ADD COLUMN org_name VARCHAR(128) NOT NULL DEFAULT ''",
        )
        .await?;
        self.apply_migration(
            "0003_geofences_org_scope",
            "ALTER TABLE geofences ADD COLUMN org_name VARCHAR(128) NOT NULL DEFAULT ''",
        )
        .await?;
        self.apply_migration(
            "0004_vehicles_org_index",
            "CREATE INDEX idx_vehicles_org ON vehicles(org_name)",
        )
        .await?;
        self.apply_migration(
            "0005_geofences_org_index",
            "CREATE INDEX idx_geofences_org ON geofences(org_name)",
        )
        .await?;
        self.apply_migration(
            "0006_terminals_heartbeat_index",
            "CREATE INDEX idx_terminals_heartbeat ON terminals(status, last_heartbeat_at)",
        )
        .await?;
        self.apply_migration(
            "0009_vehicles_org_plate_index",
            "CREATE INDEX idx_vehicles_org_plate ON vehicles(org_name, plate_no)",
        )
        .await?;
        self.apply_migration(
            "0010_refresh_tokens",
            "CREATE TABLE IF NOT EXISTS refresh_tokens (
                 id VARCHAR(64) PRIMARY KEY,
                 user_id VARCHAR(64) NOT NULL,
                 token_hash VARCHAR(64) NOT NULL UNIQUE,
                 expires_at VARCHAR(64) NOT NULL,
                 revoked_at VARCHAR(64),
                 created_at VARCHAR(64) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0011_refresh_tokens_user_index",
            "CREATE INDEX idx_refresh_tokens_user ON refresh_tokens(user_id)",
        )
        .await?;
        self.apply_migration(
            "0012_telemetry_extra_json",
            "ALTER TABLE telemetry ADD COLUMN extra_json TEXT",
        )
        .await?;
        self.apply_migration(
            "0013_terminal_profiles",
            "CREATE TABLE IF NOT EXISTS terminal_profiles (
                 terminal_id VARCHAR(64) PRIMARY KEY,
                 parameters_json TEXT,
                 attributes_json TEXT,
                 updated_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0014_terminal_registration_json",
            "ALTER TABLE terminal_profiles ADD COLUMN registration_json TEXT",
        )
        .await?;
        self.apply_migration(
            "0015_telemetry_claims",
            "CREATE TABLE IF NOT EXISTS telemetry_claims (
                 vehicle_id VARCHAR(64) NOT NULL,
                 ts VARCHAR(40) NOT NULL,
                 created_at VARCHAR(40) NOT NULL,
                 PRIMARY KEY (vehicle_id, ts)
             )",
        )
        .await?;
        self.apply_migration(
            "0016_terminal_parameter_versions",
            "CREATE TABLE IF NOT EXISTS terminal_parameter_versions (
                 id VARCHAR(64) PRIMARY KEY,
                 terminal_id VARCHAR(64) NOT NULL,
                 version INTEGER NOT NULL,
                 parameters_json TEXT NOT NULL,
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0018_key_audit",
            "CREATE TABLE IF NOT EXISTS key_audit (
                 id VARCHAR(64) PRIMARY KEY,
                 provider VARCHAR(64) NOT NULL,
                 action VARCHAR(32) NOT NULL,
                 success INTEGER NOT NULL,
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0017_pii_vault",
            "CREATE TABLE IF NOT EXISTS pii_vault (
                 id VARCHAR(64) PRIMARY KEY,
                 owner_type VARCHAR(64) NOT NULL,
                 owner_id VARCHAR(64) NOT NULL,
                 field VARCHAR(64) NOT NULL,
                 ciphertext TEXT NOT NULL,
                 updated_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        let index_sql = if self.backend == Backend::Mysql {
            "CREATE INDEX idx_pii_vault_owner ON pii_vault (owner_type, owner_id, field)"
        } else {
            "CREATE INDEX IF NOT EXISTS idx_pii_vault_owner
             ON pii_vault (owner_type, owner_id, field)"
        };
        self.apply_migration(
            "0019_gb32960_devices",
            "CREATE TABLE IF NOT EXISTS gb32960_devices (
                 vin VARCHAR(17) PRIMARY KEY,
                 enabled INTEGER NOT NULL,
                 note VARCHAR(200) NOT NULL,
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration("0018_pii_vault_index", index_sql)
            .await?;
        self.apply_migration(
            "0020_timeseries_reconciliations",
            "CREATE TABLE IF NOT EXISTS timeseries_reconciliations (
                 id VARCHAR(64) PRIMARY KEY,
                 vehicle_id VARCHAR(64) NOT NULL,
                 from_ts VARCHAR(40) NOT NULL,
                 to_ts VARCHAR(40) NOT NULL,
                 pg_count BIGINT NOT NULL,
                 td_count BIGINT NOT NULL,
                 count_delta BIGINT NOT NULL,
                 consistent INTEGER NOT NULL,
                 checked_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0025_webhook_deliveries",
            "CREATE TABLE IF NOT EXISTS webhook_deliveries (
                 id VARCHAR(64) PRIMARY KEY,
                 webhook_id VARCHAR(64) NOT NULL,
                 event VARCHAR(64) NOT NULL,
                 payload TEXT NOT NULL,
                 status VARCHAR(16) NOT NULL,
                 attempts INTEGER NOT NULL,
                 last_error VARCHAR(512) NULL,
                 created_at VARCHAR(40) NOT NULL,
                 delivered_at VARCHAR(40) NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0026_webhook_delivery_next_attempt",
            "ALTER TABLE webhook_deliveries ADD COLUMN next_attempt_at VARCHAR(40) NULL",
        )
        .await?;
        self.apply_migration(
            "0027_webhook_delivery_replayed_at",
            "ALTER TABLE webhook_deliveries ADD COLUMN replayed_at VARCHAR(40) NULL",
        )
        .await?;
        let audit_index = if self.is_mysql() {
            "CREATE INDEX idx_audit_activation ON audit_logs(action, target, created_at)"
        } else {
            "CREATE INDEX IF NOT EXISTS idx_audit_activation
             ON audit_logs(action, target, created_at)"
        };
        self.apply_migration(
            "0038_ota_batches",
            "CREATE TABLE IF NOT EXISTS ota_batches (
                 id VARCHAR(64) PRIMARY KEY,
                 org_name VARCHAR(128) NOT NULL,
                 firmware_version VARCHAR(64) NOT NULL,
                 url VARCHAR(512) NOT NULL,
                 sha256 VARCHAR(64) NOT NULL,
                 created_by VARCHAR(128) NOT NULL,
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0039_ota_batch_items",
            "CREATE TABLE IF NOT EXISTS ota_batch_items (
                 batch_id VARCHAR(64) NOT NULL,
                 vehicle_id VARCHAR(64) NOT NULL,
                 job_id VARCHAR(64) NOT NULL,
                 PRIMARY KEY (batch_id, vehicle_id)
             )",
        )
        .await?;
        self.apply_migration(
            "0040_ota_batch_approval",
            "ALTER TABLE ota_batches ADD COLUMN approval_status VARCHAR(20) NOT NULL DEFAULT 'approved'",
        )
        .await?;
        self.apply_migration("0037_audit_activation_index", audit_index)
            .await?;
        self.apply_migration(
            "0036_key_nonces",
            "CREATE TABLE IF NOT EXISTS key_nonces (
                 key_id VARCHAR(64) NOT NULL,
                 nonce VARCHAR(128) NOT NULL,
                 used_at VARCHAR(40) NOT NULL,
                 PRIMARY KEY (key_id, nonce)
             )",
        )
        .await?;
        self.apply_migration(
            "0035_vehicle_owners",
            "CREATE TABLE IF NOT EXISTS vehicle_owners (
                 vehicle_id VARCHAR(64) NOT NULL,
                 user_id VARCHAR(64) NOT NULL,
                 username VARCHAR(128) NOT NULL,
                 role VARCHAR(16) NOT NULL,
                 bound_at VARCHAR(40) NOT NULL,
                 PRIMARY KEY (vehicle_id, user_id)
             )",
        )
        .await?;
        self.apply_migration(
            "0033_device_shadows",
            "CREATE TABLE IF NOT EXISTS device_shadows (
                 vehicle_id VARCHAR(64) PRIMARY KEY,
                 desired_json TEXT NOT NULL,
                 reported_json TEXT NOT NULL,
                 version BIGINT NOT NULL,
                 updated_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0034_ota_jobs",
            "CREATE TABLE IF NOT EXISTS ota_jobs (
                 id VARCHAR(64) PRIMARY KEY,
                 vehicle_id VARCHAR(64) NOT NULL,
                 org_name VARCHAR(128) NOT NULL,
                 firmware_version VARCHAR(64) NOT NULL,
                 url VARCHAR(512) NOT NULL,
                 sha256 VARCHAR(64) NOT NULL,
                 status VARCHAR(24) NOT NULL,
                 created_by VARCHAR(128) NOT NULL,
                 error VARCHAR(512) NULL,
                 created_at VARCHAR(40) NOT NULL,
                 updated_at VARCHAR(40) NOT NULL,
                 completed_at VARCHAR(40) NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0032_vehicle_keys",
            "CREATE TABLE IF NOT EXISTS vehicle_keys (
                 id VARCHAR(64) PRIMARY KEY,
                 vehicle_id VARCHAR(64) NOT NULL,
                 org_name VARCHAR(128) NOT NULL,
                 subject_type VARCHAR(16) NOT NULL,
                 subject_name VARCHAR(128) NOT NULL,
                 permissions VARCHAR(256) NOT NULL,
                 key_hash VARCHAR(64) NOT NULL UNIQUE,
                 valid_from VARCHAR(40) NOT NULL,
                 valid_until VARCHAR(40) NOT NULL,
                 revoked_at VARCHAR(40) NULL,
                 created_by VARCHAR(128) NOT NULL,
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0031_vehicle_activation",
            "CREATE TABLE IF NOT EXISTS vehicle_activation (
                 vehicle_id VARCHAR(64) PRIMARY KEY,
                 org_name VARCHAR(128) NOT NULL,
                 status VARCHAR(16) NOT NULL,
                 code_hash VARCHAR(64) NULL,
                 code_expires_at VARCHAR(40) NULL,
                 activated_by VARCHAR(128) NULL,
                 activated_at VARCHAR(40) NULL,
                 created_at VARCHAR(40) NOT NULL,
                 updated_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0030_resellers",
            "CREATE TABLE IF NOT EXISTS resellers (
                 parent_org VARCHAR(128) NOT NULL,
                 child_org VARCHAR(128) NOT NULL,
                 created_at VARCHAR(40) NOT NULL,
                 PRIMARY KEY (parent_org, child_org)
             )",
        )
        .await?;
        self.apply_migration(
            "0029_api_key_usage",
            "CREATE TABLE IF NOT EXISTS api_key_usage (
                 api_key_id VARCHAR(64) NOT NULL,
                 day VARCHAR(10) NOT NULL,
                 requests BIGINT NOT NULL,
                 PRIMARY KEY (api_key_id, day)
             )",
        )
        .await?;
        self.apply_migration(
            "0028_jt809_inbound",
            "CREATE TABLE IF NOT EXISTS jt809_inbound_messages (
                 id VARCHAR(64) PRIMARY KEY,
                 msg_id INTEGER NOT NULL,
                 sub_type INTEGER NOT NULL,
                 body TEXT NOT NULL,
                 received_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0024_webhooks",
            "CREATE TABLE IF NOT EXISTS webhooks (
                 id VARCHAR(64) PRIMARY KEY,
                 org_name VARCHAR(128) NOT NULL,
                 url VARCHAR(512) NOT NULL,
                 secret VARCHAR(128) NOT NULL,
                 active INTEGER NOT NULL,
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0023_api_keys",
            "CREATE TABLE IF NOT EXISTS api_keys (
                 id VARCHAR(64) PRIMARY KEY,
                 org_name VARCHAR(128) NOT NULL,
                 name VARCHAR(128) NOT NULL,
                 key_hash VARCHAR(64) NOT NULL UNIQUE,
                 prefix VARCHAR(16) NOT NULL,
                 role VARCHAR(32) NOT NULL,
                 created_at VARCHAR(40) NOT NULL,
                 last_used_at VARCHAR(40) NULL,
                 revoked_at VARCHAR(40) NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0022_org_branding",
            "CREATE TABLE IF NOT EXISTS org_branding (
                 org_name VARCHAR(128) PRIMARY KEY,
                 brand_name VARCHAR(128) NOT NULL,
                 logo_url VARCHAR(512) NULL,
                 primary_color VARCHAR(32) NOT NULL,
                 updated_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0021_timeseries_reconciliations_time_index",
            "CREATE INDEX idx_timeseries_reconciliations_time
             ON timeseries_reconciliations(checked_at)",
        )
        .await?;
        self.apply_migration(
            "0022_timeseries_reconciliations_org",
            "ALTER TABLE timeseries_reconciliations ADD COLUMN org_name VARCHAR(128) NOT NULL DEFAULT ''",
        )
        .await?;
        self.apply_migration(
            "0023_reconciliation_export_jobs",
            "CREATE TABLE IF NOT EXISTS reconciliation_export_jobs (
                 id VARCHAR(64) PRIMARY KEY,
                 status VARCHAR(16) NOT NULL,
                 org_name VARCHAR(128) NOT NULL DEFAULT '',
                 vehicle_id VARCHAR(64),
                 consistent INTEGER,
                 max_rows BIGINT NOT NULL,
                 rows_written BIGINT NOT NULL DEFAULT 0,
                 file_path VARCHAR(512),
                 error TEXT,
                 created_at VARCHAR(40) NOT NULL,
                 updated_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0024_reconciliation_export_cursor_ts",
            "ALTER TABLE reconciliation_export_jobs ADD COLUMN cursor_ts VARCHAR(40)",
        )
        .await?;
        self.apply_migration(
            "0025_reconciliation_export_cursor_id",
            "ALTER TABLE reconciliation_export_jobs ADD COLUMN cursor_id VARCHAR(64)",
        )
        .await?;
        self.apply_migration(
            "0026_reconciliation_export_lease",
            "ALTER TABLE reconciliation_export_jobs ADD COLUMN lease_owner VARCHAR(64)",
        )
        .await?;
        self.apply_migration(
            "0027_reconciliation_export_lease_until",
            "ALTER TABLE reconciliation_export_jobs ADD COLUMN lease_until VARCHAR(40)",
        )
        .await?;
        self.apply_migration(
            "0028_export_download_tokens",
            "CREATE TABLE IF NOT EXISTS export_download_tokens (
                 jti VARCHAR(64) PRIMARY KEY,
                 job_id VARCHAR(64) NOT NULL,
                 expires_at VARCHAR(40) NOT NULL,
                 used_at VARCHAR(40),
                 created_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        self.apply_migration(
            "0029_export_download_tokens_job_index",
            "CREATE INDEX idx_export_download_tokens_job
             ON export_download_tokens(job_id)",
        )
        .await?;
        self.apply_migration(
            "0030_export_alert_state",
            "CREATE TABLE IF NOT EXISTS export_alert_state (
                 job_id VARCHAR(64) PRIMARY KEY,
                 last_sent_at VARCHAR(40) NOT NULL
             )",
        )
        .await?;
        Ok(())
    }

    async fn ensure_migration_table(&self) -> AppResult<()> {
        if self.backend == Backend::Postgres {
            let mut tx = self.pool.begin().await?;
            if let Err(error) = sqlx::query("SELECT pg_advisory_xact_lock($1)")
                .bind(SCHEMA_LOCK_ID)
                .execute(&mut *tx)
                .await
            {
                if self.kingbase {
                    tracing::warn!(%error, "Kingbase advisory lock unavailable; continuing migration table DDL");
                } else {
                    return Err(error.into());
                }
            }
            sqlx::query(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                     version TEXT PRIMARY KEY,
                     applied_at TEXT NOT NULL
                 )",
            )
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
        } else {
            let ddl = if self.backend == Backend::Mysql {
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                     version VARCHAR(64) PRIMARY KEY,
                     applied_at VARCHAR(64) NOT NULL
                 )"
            } else {
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                     version TEXT PRIMARY KEY,
                     applied_at TEXT NOT NULL
                 )"
            };
            sqlx::query(ddl).execute(&self.pool).await?;
        }
        Ok(())
    }

    async fn apply_migration(&self, version: &str, sql: &str) -> AppResult<()> {
        let exists = self
            .query("SELECT COUNT(*) FROM schema_migrations WHERE version = ?1")
            .bind(version)
            .fetch_one(self.pool())
            .await?;
        if exists.try_get::<i64, _>(0)? > 0 {
            return Ok(());
        }
        let result = sqlx::query(sql).execute(&self.pool).await;
        if let Err(error) = &result {
            // Tolerate a manually pre-added column: only the duplicate-column
            // error is ignored, then the migration is recorded.
            let text = error.to_string().to_ascii_lowercase();
            if !(text.contains("duplicate column")
                || text.contains("already exists")
                || text.contains("duplicate key name")
                || text.contains("pg_type_typname_nsp_index")
                || text.contains("duplicate key value violates unique constraint"))
            {
                result?;
            }
        }
        let insert = if self.is_mysql() {
            "INSERT INTO schema_migrations (version, applied_at)
             VALUES (?1, ?2)
             ON DUPLICATE KEY UPDATE version = version"
        } else {
            "INSERT INTO schema_migrations (version, applied_at)
             VALUES (?1, ?2)
             ON CONFLICT(version) DO NOTHING"
        };
        self.query(insert)
            .bind(version)
            .bind(crate::util::now_iso())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn schema_versions(&self) -> AppResult<Vec<String>> {
        let rows = sqlx::query("SELECT version FROM schema_migrations ORDER BY version")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .map(|row| row.try_get::<String, _>(0))
            .collect::<Result<Vec<_>, _>>()?)
    }
}
