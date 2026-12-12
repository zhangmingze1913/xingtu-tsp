//! Admin IAM user management.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::{hash_password, AuthUser},
    error::AppError,
    models::User,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
    pub display_name: String,
    pub role: String,
    #[serde(default)]
    pub org_name: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub display_name: String,
    pub role: String,
    #[serde(default)]
    pub org_name: String,
}

fn validate_role(role: &str) -> Result<(), AppError> {
    if matches!(role, "admin" | "operator" | "viewer") {
        Ok(())
    } else {
        Err(AppError::bad_request("role must be admin/operator/viewer"))
    }
}

fn validate_text(value: &str, field: &str, max: usize) -> Result<(), AppError> {
    if value.trim().is_empty() || value.chars().count() > max {
        return Err(AppError::bad_request(format!(
            "{field} must be 1..={max} characters"
        )));
    }
    Ok(())
}

pub async fn list(State(state): State<AppState>, user: AuthUser) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    let users = state.db.list_users().await?;
    Ok(Json(json!({"items": users})))
}

pub async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<User>), AppError> {
    user.require_admin()?;
    let username = payload.username.trim();
    if username.len() < 3
        || username.len() > 64
        || !username
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
    {
        return Err(AppError::bad_request(
            "username must be 3..=64 ASCII letters/digits/._-",
        ));
    }
    if payload.password.len() < 8 || payload.password.len() > 128 {
        return Err(AppError::bad_request("password must be 8..=128 characters"));
    }
    validate_text(payload.display_name.trim(), "display_name", 128)?;
    validate_role(payload.role.trim())?;
    validate_text(payload.org_name.trim(), "org_name", 128)?;
    if state.db.find_user_by_username(username).await?.is_some() {
        return Err(AppError::conflict("username already exists"));
    }
    let created = state
        .db
        .create_user(
            username,
            &hash_password(&payload.password)?,
            payload.display_name.trim(),
            payload.role.trim(),
            payload.org_name.trim(),
        )
        .await?;
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "iam.user.create",
            &created.id,
            &format!("username={username};role={}", payload.role.trim()),
        )
        .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<UpdateUserRequest>,
) -> Result<Json<User>, AppError> {
    user.require_admin()?;
    validate_text(payload.display_name.trim(), "display_name", 128)?;
    validate_role(payload.role.trim())?;
    validate_text(payload.org_name.trim(), "org_name", 128)?;
    let target = state
        .db
        .find_user_by_id(&id)
        .await?
        .ok_or_else(|| AppError::not_found("user not found"))?;
    if target.role == "admin"
        && payload.role.trim() != "admin"
        && state.db.admin_count().await? <= 1
    {
        return Err(AppError::conflict("cannot demote the last admin"));
    }
    if !state
        .db
        .update_user_access(
            &id,
            payload.display_name.trim(),
            payload.role.trim(),
            payload.org_name.trim(),
        )
        .await?
    {
        return Err(AppError::not_found("user not found"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "iam.user.update",
            &id,
            &format!("role={}", payload.role.trim()),
        )
        .await?;
    state.revoke_user_tokens(&id).await?;
    if let Err(error) = state.db.revoke_refresh_for_user(&id).await {
        tracing::warn!(%error, "failed to revoke refresh tokens for updated user");
    }
    state
        .db
        .find_user_by_id(&id)
        .await?
        .ok_or_else(|| AppError::not_found("user not found"))
        .map(Json)
}

pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    if id == user.id {
        return Err(AppError::bad_request("cannot delete the current user"));
    }
    let target = state
        .db
        .find_user_by_id(&id)
        .await?
        .ok_or_else(|| AppError::not_found("user not found"))?;
    if target.role == "admin" && state.db.admin_count().await? <= 1 {
        return Err(AppError::conflict("cannot delete the last admin"));
    }
    if !state.db.delete_user(&id).await? {
        return Err(AppError::not_found("user not found"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "iam.user.delete",
            &id,
            &format!("username={}", target.username),
        )
        .await?;
    state.revoke_user_tokens(&id).await?;
    if let Err(error) = state.db.revoke_refresh_for_user(&id).await {
        tracing::warn!(%error, "failed to revoke refresh tokens for deleted user");
    }
    Ok(Json(json!({"id": id, "deleted": true})))
}

pub async fn reset_password(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(payload): Json<ResetPasswordRequest>,
) -> Result<Json<Value>, AppError> {
    user.require_admin()?;
    if payload.password.len() < 8 || payload.password.len() > 128 {
        return Err(AppError::bad_request("password must be 8..=128 characters"));
    }
    if state.db.find_user_by_id(&id).await?.is_none() {
        return Err(AppError::not_found("user not found"));
    }
    if !state
        .db
        .update_user_password(&id, &hash_password(&payload.password)?)
        .await?
    {
        return Err(AppError::not_found("user not found"));
    }
    state
        .db
        .audit(
            Some(&user.id),
            Some(&user.username),
            "iam.user.password_reset",
            &id,
            "",
        )
        .await?;
    state.revoke_user_tokens(&id).await?;
    if let Err(error) = state.db.revoke_refresh_for_user(&id).await {
        tracing::warn!(%error, "failed to revoke refresh tokens after password reset");
    }
    Ok(Json(json!({"id": id, "password_reset": true})))
}
