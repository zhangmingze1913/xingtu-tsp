//! Public white-label branding and organization overrides.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::{auth::AuthUser, error::AppError, state::AppState};

#[derive(Debug, Clone, Serialize)]
pub struct Branding {
    pub name: String,
    pub logo_url: Option<String>,
    pub primary_color: String,
}

#[derive(Debug, Deserialize)]
pub struct BrandingQuery {
    pub org: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BrandingUpdate {
    pub name: String,
    pub logo_url: Option<String>,
    pub primary_color: String,
}

fn validate(payload: &BrandingUpdate) -> Result<(), AppError> {
    if payload.name.trim().is_empty() || payload.name.chars().count() > 128 {
        return Err(AppError::bad_request(
            "brand name must be 1..=128 characters",
        ));
    }
    let color = payload.primary_color.trim();
    let valid_color = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if !valid_color {
        return Err(AppError::bad_request("primary_color must be #RRGGBB"));
    }
    if payload
        .logo_url
        .as_deref()
        .is_some_and(|url| !(url.starts_with("https://") || url.starts_with("/")))
    {
        return Err(AppError::bad_request("logo_url must be https:// or /path"));
    }
    Ok(())
}

pub async fn get(
    State(state): State<AppState>,
    Query(query): Query<BrandingQuery>,
) -> Result<Json<Branding>, AppError> {
    if let Some(org) = query.org.as_deref().filter(|org| !org.trim().is_empty()) {
        if let Some(brand) = state.db.org_branding(org).await? {
            return Ok(Json(Branding {
                name: brand.name,
                logo_url: brand.logo_url,
                primary_color: brand.primary_color,
            }));
        }
    }
    Ok(Json(Branding {
        name: state.config.brand_name.clone(),
        logo_url: state.config.brand_logo_url.clone(),
        primary_color: state.config.brand_primary_color.clone(),
    }))
}

pub async fn put(
    State(state): State<AppState>,
    user: AuthUser,
    Path(org): Path<String>,
    Json(payload): Json<BrandingUpdate>,
) -> Result<Json<Branding>, AppError> {
    user.require_admin()?;
    if org.trim().is_empty() || org.chars().count() > 128 {
        return Err(AppError::bad_request("org must be 1..=128 characters"));
    }
    validate(&payload)?;
    state
        .db
        .set_org_branding(
            org.trim(),
            payload.name.trim(),
            payload.logo_url.as_deref(),
            payload.primary_color.trim(),
        )
        .await?;
    Ok(Json(Branding {
        name: payload.name.trim().to_string(),
        logo_url: payload.logo_url,
        primary_color: payload.primary_color.trim().to_string(),
    }))
}
