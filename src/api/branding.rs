//! Public white-label branding endpoint.
//!
//! This is the first Phase-4 slice: deployment/tenant branding is served to
//! clients without requiring a login. Per-tenant overrides and admin editing
//! are future work.

use axum::{extract::State, Json};
use serde::Serialize;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct Branding {
    pub name: String,
    pub logo_url: Option<String>,
    pub primary_color: String,
}

pub async fn get(State(state): State<AppState>) -> Json<Branding> {
    Json(Branding {
        name: state.config.brand_name.clone(),
        logo_url: state.config.brand_logo_url.clone(),
        primary_color: state.config.brand_primary_color.clone(),
    })
}
