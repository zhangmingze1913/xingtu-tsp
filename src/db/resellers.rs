//! Reseller/partner organization mappings.

use sqlx::Row;

use crate::{error::AppResult, util::now_iso};

use super::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignReseller {
    Created,
    Exists,
    Cycle,
}

fn has_path(from: &str, to: &str, edges: &[(String, String)]) -> bool {
    if from == to {
        return true;
    }
    let mut stack = vec![from.to_string()];
    let mut seen = std::collections::HashSet::new();
    while let Some(node) = stack.pop() {
        if !seen.insert(node.clone()) {
            continue;
        }
        for (parent, child) in edges {
            if *parent == node {
                if child == to {
                    return true;
                }
                stack.push(child.clone());
            }
        }
    }
    false
}

impl Db {
    pub async fn assign_reseller(
        &self,
        parent_org: &str,
        child_org: &str,
    ) -> AppResult<AssignReseller> {
        let exists = self
            .query(
                "SELECT COUNT(*) FROM resellers
                 WHERE parent_org = ?1 AND child_org = ?2",
            )
            .bind(parent_org)
            .bind(child_org)
            .fetch_one(self.pool())
            .await?;
        if exists.get::<i64, _>(0) > 0 {
            return Ok(AssignReseller::Exists);
        }
        let edges = self.list_resellers().await?;
        if has_path(child_org, parent_org, &edges) {
            return Ok(AssignReseller::Cycle);
        }
        self.query(
            "INSERT INTO resellers (parent_org, child_org, created_at)
             VALUES (?1, ?2, ?3)",
        )
        .bind(parent_org)
        .bind(child_org)
        .bind(now_iso())
        .execute(self.pool())
        .await?;
        Ok(AssignReseller::Created)
    }

    pub async fn remove_reseller(&self, parent_org: &str, child_org: &str) -> AppResult<bool> {
        let result = self
            .query("DELETE FROM resellers WHERE parent_org = ?1 AND child_org = ?2")
            .bind(parent_org)
            .bind(child_org)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn list_resellers(&self) -> AppResult<Vec<(String, String)>> {
        let rows = self
            .query("SELECT parent_org, child_org FROM resellers ORDER BY parent_org, child_org")
            .fetch_all(self.pool())
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reseller_mapping_is_unique() {
        let db = Db::in_memory().await.expect("db");
        assert_eq!(
            db.assign_reseller("Partner", "Org-A")
                .await
                .expect("assign"),
            AssignReseller::Created
        );
        assert_eq!(
            db.assign_reseller("Partner", "Org-A").await.expect("dup"),
            AssignReseller::Exists
        );
        assert_eq!(
            db.assign_reseller("Org-A", "Partner").await.expect("cycle"),
            AssignReseller::Cycle
        );
        let rows = db.list_resellers().await.expect("list");
        assert_eq!(rows, vec![("Partner".to_string(), "Org-A".to_string())]);
    }
}
