//! Organization integration-config cleanup.

use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};

use crate::{auth::AuthUser, error::AppError, state::AppState};

pub async fn purge(
    State(state): State<AppState>,
    user: AuthUser,
    Path(org): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let org = org.trim();
    if org.is_empty() || org.chars().count() > 128 {
        return Err(AppError::bad_request("org must be 1..=128 characters"));
    }
    let cleanup = state.db.purge_org_integrations(org).await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "org.purge",
            org,
            &format!(
                "keys={};webhooks={};branding={};resellers={}",
                cleanup.api_keys, cleanup.webhooks, cleanup.branding, cleanup.resellers
            ),
        )
        .await?;
    Ok(Json(json!({
        "org_name": org,
        "cleanup": cleanup,
        "note": "vehicles/users/telemetry are not deleted"
    })))
}
