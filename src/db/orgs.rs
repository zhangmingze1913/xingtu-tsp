//! Organization lifecycle cleanup for integration configuration.
//!
//! This deliberately does not delete vehicles, users, alerts or telemetry.

use crate::error::AppResult;

use super::Db;

#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct OrgCleanup {
    pub api_keys: u64,
    pub api_key_usage: u64,
    pub webhooks: u64,
    pub webhook_deliveries: u64,
    pub branding: u64,
    pub resellers: u64,
}

impl Db {
    pub async fn purge_org_integrations(&self, org_name: &str) -> AppResult<OrgCleanup> {
        let mut tx = self.pool().begin().await?;
        let usage = self
            .query(
                "DELETE FROM api_key_usage
                 WHERE api_key_id IN (SELECT id FROM api_keys WHERE org_name = ?1)",
            )
            .bind(org_name)
            .execute(&mut tx)
            .await?
            .rows_affected();
        let deliveries = self
            .query(
                "DELETE FROM webhook_deliveries
                 WHERE webhook_id IN (SELECT id FROM webhooks WHERE org_name = ?1)",
            )
            .bind(org_name)
            .execute(&mut tx)
            .await?
            .rows_affected();
        let keys = self
            .query("DELETE FROM api_keys WHERE org_name = ?1")
            .bind(org_name)
            .execute(&mut tx)
            .await?
            .rows_affected();
        let hooks = self
            .query("DELETE FROM webhooks WHERE org_name = ?1")
            .bind(org_name)
            .execute(&mut tx)
            .await?
            .rows_affected();
        let branding = self
            .query("DELETE FROM org_branding WHERE org_name = ?1")
            .bind(org_name)
            .execute(&mut tx)
            .await?
            .rows_affected();
        let resellers = self
            .query("DELETE FROM resellers WHERE parent_org = ?1 OR child_org = ?1")
            .bind(org_name)
            .execute(&mut tx)
            .await?
            .rows_affected();
        tx.commit().await?;
        Ok(OrgCleanup {
            api_keys: keys,
            api_key_usage: usage,
            webhooks: hooks,
            webhook_deliveries: deliveries,
            branding,
            resellers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn org_cleanup_removes_integration_config_only() {
        let db = Db::in_memory().await.expect("db");
        db.create_api_key("Org", "key", "hash", "tsp_x", "viewer")
            .await
            .expect("key");
        db.create_webhook("Org", "https://example/hook", "secret")
            .await
            .expect("hook");
        db.set_org_branding("Org", "Brand", None, "#112233")
            .await
            .expect("brand");
        db.assign_reseller("Partner", "Org")
            .await
            .expect("reseller");
        let cleanup = db.purge_org_integrations("Org").await.expect("cleanup");
        assert_eq!(cleanup.api_keys, 1);
        assert_eq!(cleanup.webhooks, 1);
        assert_eq!(cleanup.branding, 1);
        assert_eq!(cleanup.resellers, 1);
        assert!(db.list_api_keys().await.expect("keys").is_empty());
        assert!(db.list_webhooks().await.expect("hooks").is_empty());
        assert!(db.org_branding("Org").await.expect("brand").is_none());
    }
}
