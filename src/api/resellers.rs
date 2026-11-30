//! Reseller/partner mapping admin endpoints.

use axum::{extract::State, http::StatusCode, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{auth::AuthUser, error::AppError, state::AppState};

#[derive(Debug, Deserialize)]
pub struct AssignReseller {
    pub parent_org: String,
    pub child_org: String,
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let rows = state.db.list_resellers().await?;
    Ok(Json(json!({
        "items": rows.into_iter().map(|(parent_org, child_org)| json!({
            "parent_org": parent_org,
            "child_org": child_org
        })).collect::<Vec<_>>()
    })))
}

pub async fn assign(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<AssignReseller>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    user.require_admin()?;
    let parent = payload.parent_org.trim();
    let child = payload.child_org.trim();
    if parent.is_empty()
        || child.is_empty()
        || parent.chars().count() > 128
        || child.chars().count() > 128
    {
        return Err(AppError::bad_request(
            "org names must be 1..=128 characters",
        ));
    }
    if parent == child {
        return Err(AppError::bad_request("parent and child org must differ"));
    }
    match state.db.assign_reseller(parent, child).await? {
        crate::db::resellers::AssignReseller::Created => {
            state
                .db
                .audit(
                    Some(&user.id),
                    Some(&user.username),
                    "reseller.assign",
                    &format!("{parent}->{child}"),
                    "",
                )
                .await?;
            Ok((
                StatusCode::CREATED,
                Json(json!({"parent_org": parent, "child_org": child})),
            ))
        }
        crate::db::resellers::AssignReseller::Exists => {
            Err(AppError::conflict("reseller mapping already exists"))
        }
        crate::db::resellers::AssignReseller::Cycle => Err(AppError::bad_request(
            "reseller mapping would create a cycle",
        )),
    }
}

pub async fn remove(
    State(state): State<AppState>,
    user: AuthUser,
    axum::extract::Path((parent, child)): axum::extract::Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    if !state.db.remove_reseller(&parent, &child).await? {
        return Err(AppError::not_found("reseller mapping not found"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "reseller.remove",
            &format!("{parent}->{child}"),
            "",
        )
        .await?;
    Ok(Json(
        json!({"parent_org": parent, "child_org": child, "deleted": true}),
    ))
}
