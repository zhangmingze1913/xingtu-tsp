//! Tenant/organization branding overrides.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone)]
pub struct OrgBranding {
    pub org_name: String,
    pub name: String,
    pub logo_url: Option<String>,
    pub primary_color: String,
}

impl Db {
    pub async fn org_branding(&self, org_name: &str) -> AppResult<Option<OrgBranding>> {
        let row = self
            .query(
                "SELECT org_name, brand_name, logo_url, primary_color
                 FROM org_branding WHERE org_name = ?1",
            )
            .bind(org_name)
            .fetch_optional(self.pool())
            .await?;
        Ok(row.map(|row| OrgBranding {
            org_name: row.get(0),
            name: row.get(1),
            logo_url: row.get(2),
            primary_color: row.get(3),
        }))
    }

    pub async fn set_org_branding(
        &self,
        org_name: &str,
        name: &str,
        logo_url: Option<&str>,
        primary_color: &str,
    ) -> AppResult<()> {
        let updated_at = now_iso();
        if self.is_mysql() {
            self.query(
                "INSERT INTO org_branding
                 (org_name, brand_name, logo_url, primary_color, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON DUPLICATE KEY UPDATE brand_name = VALUES(brand_name),
                    logo_url = VALUES(logo_url),
                    primary_color = VALUES(primary_color),
                    updated_at = VALUES(updated_at)",
            )
            .bind(org_name)
            .bind(name)
            .bind(logo_url)
            .bind(primary_color)
            .bind(updated_at)
            .execute(self.pool())
            .await?;
        } else {
            self.query(
                "INSERT INTO org_branding
                 (org_name, brand_name, logo_url, primary_color, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(org_name) DO UPDATE SET
                    brand_name = excluded.brand_name,
                    logo_url = excluded.logo_url,
                    primary_color = excluded.primary_color,
                    updated_at = excluded.updated_at",
            )
            .bind(org_name)
            .bind(name)
            .bind(logo_url)
            .bind(primary_color)
            .bind(updated_at)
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
    async fn org_branding_is_upserted() {
        let db = Db::in_memory().await.expect("db");
        assert!(db.org_branding("Org A").await.unwrap().is_none());
        db.set_org_branding("Org A", "Brand A", None, "#112233")
            .await
            .unwrap();
        let brand = db.org_branding("Org A").await.unwrap().expect("brand");
        assert_eq!(brand.name, "Brand A");
        assert_eq!(brand.primary_color, "#112233");
        db.set_org_branding("Org A", "Brand B", Some("https://x/logo"), "#445566")
            .await
            .unwrap();
        let brand = db.org_branding("Org A").await.unwrap().expect("brand");
        assert_eq!(brand.name, "Brand B");
        assert_eq!(brand.logo_url.as_deref(), Some("https://x/logo"));
    }
}
