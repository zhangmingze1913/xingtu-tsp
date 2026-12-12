//! Operations analytics API.

use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{Duration, Utc};
use serde::Deserialize;

use crate::{auth::AuthUser, error::AppError, state::AppState};

#[derive(Debug, Deserialize)]
pub struct AnalyticsQuery {
    pub days: Option<i64>,
}

pub async fn operations(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<AnalyticsQuery>,
) -> Result<Json<crate::db::analytics::OperationsAnalytics>, AppError> {
    let days = query.days.unwrap_or(7).clamp(1, 90);
    let from = (Utc::now() - Duration::days(days)).to_rfc3339();
    Ok(Json(
        state
            .db
            .operations_analytics(user.org_filter(), &from)
            .await?,
    ))
}
