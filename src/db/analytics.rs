//! Operations analytics over existing telemetry/alerts/trips tables.

use serde::Serialize;
use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Serialize)]
pub struct AnalyticsFleet {
    pub vehicles: i64,
    pub reporting_vehicles: i64,
    pub telemetry_points: i64,
    pub distance_km: f64,
    pub alerts: i64,
    pub trips: i64,
}

#[derive(Debug, Serialize)]
pub struct AnalyticsCount {
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Serialize)]
pub struct AnalyticsTopVehicle {
    pub vehicle_id: String,
    pub plate_no: String,
    pub telemetry_points: i64,
    pub distance_km: f64,
}

#[derive(Debug, Serialize)]
pub struct OperationsAnalytics {
    pub generated_at: String,
    pub from: String,
    pub fleet: AnalyticsFleet,
    pub alerts_by_type: Vec<AnalyticsCount>,
    pub safety: Vec<AnalyticsCount>,
    pub top_vehicles: Vec<AnalyticsTopVehicle>,
}

impl Db {
    pub async fn operations_analytics(
        &self,
        org: &str,
        from: &str,
    ) -> AppResult<OperationsAnalytics> {
        let fleet_sql = self.sql(
            "SELECT
                (SELECT COUNT(*) FROM vehicles v WHERE (?1 = '*' OR v.org_name = ?1)),
                (SELECT COUNT(DISTINCT t.vehicle_id) FROM telemetry t
                 JOIN vehicles v ON v.id = t.vehicle_id
                 WHERE t.ts >= ?2 AND (?1 = '*' OR v.org_name = ?1)),
                (SELECT COUNT(*) FROM telemetry t
                 JOIN vehicles v ON v.id = t.vehicle_id
                 WHERE t.ts >= ?2 AND (?1 = '*' OR v.org_name = ?1)),
                (SELECT COALESCE(SUM(max_odo - min_odo), 0) FROM (
                    SELECT t.vehicle_id, MAX(t.odometer_km) AS max_odo, MIN(t.odometer_km) AS min_odo
                    FROM telemetry t
                    JOIN vehicles v ON v.id = t.vehicle_id
                    WHERE t.ts >= ?2 AND (?1 = '*' OR v.org_name = ?1)
                    GROUP BY t.vehicle_id
                 ) d),
                (SELECT COUNT(*) FROM alerts a
                 JOIN vehicles v ON v.id = a.vehicle_id
                 WHERE a.ts >= ?2 AND (?1 = '*' OR v.org_name = ?1)),
                (SELECT COUNT(*) FROM trips tr
                 JOIN vehicles v ON v.id = tr.vehicle_id
                 WHERE tr.start_ts >= ?2 AND (?1 = '*' OR v.org_name = ?1))",
        );
        let row = self
            .query(&fleet_sql)
            .bind(org)
            .bind(from)
            .fetch_one(self.pool())
            .await?;
        let fleet = AnalyticsFleet {
            vehicles: row.get(0),
            reporting_vehicles: row.get(1),
            telemetry_points: row.get(2),
            distance_km: row.get(3),
            alerts: row.get(4),
            trips: row.get(5),
        };

        let alerts_sql = self.sql(
            "SELECT a.alert_type, COUNT(*) FROM alerts a
             JOIN vehicles v ON v.id = a.vehicle_id
             WHERE a.ts >= ?2 AND (?1 = '*' OR v.org_name = ?1)
             GROUP BY a.alert_type ORDER BY COUNT(*) DESC LIMIT 20",
        );
        let alerts_by_type = self
            .query(&alerts_sql)
            .bind(org)
            .bind(from)
            .fetch_all(self.pool())
            .await?
            .into_iter()
            .map(|row| AnalyticsCount {
                name: row.get(0),
                count: row.get(1),
            })
            .collect();

        let safety_sql = self.sql(
            "SELECT a.alert_type, COUNT(*) FROM alerts a
             JOIN vehicles v ON v.id = a.vehicle_id
             WHERE a.ts >= ?2 AND a.alert_type IN ('overspeed', 'harsh_brake', 'collision')
               AND (?1 = '*' OR v.org_name = ?1)
             GROUP BY a.alert_type ORDER BY a.alert_type",
        );
        let safety = self
            .query(&safety_sql)
            .bind(org)
            .bind(from)
            .fetch_all(self.pool())
            .await?
            .into_iter()
            .map(|row| AnalyticsCount {
                name: row.get(0),
                count: row.get(1),
            })
            .collect();

        let top_sql = self.sql(
            "SELECT v.id, v.plate_no, COUNT(*),
                    COALESCE(MAX(t.odometer_km) - MIN(t.odometer_km), 0)
             FROM telemetry t
             JOIN vehicles v ON v.id = t.vehicle_id
             WHERE t.ts >= ?2 AND (?1 = '*' OR v.org_name = ?1)
             GROUP BY v.id, v.plate_no
             ORDER BY COUNT(*) DESC, v.plate_no LIMIT 10",
        );
        let top_vehicles = self
            .query(&top_sql)
            .bind(org)
            .bind(from)
            .fetch_all(self.pool())
            .await?
            .into_iter()
            .map(|row| AnalyticsTopVehicle {
                vehicle_id: row.get(0),
                plate_no: row.get(1),
                telemetry_points: row.get(2),
                distance_km: row.get(3),
            })
            .collect();

        Ok(OperationsAnalytics {
            generated_at: now_iso(),
            from: from.to_string(),
            fleet,
            alerts_by_type,
            safety,
            top_vehicles,
        })
    }
}
