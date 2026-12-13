use axum::extract::{Path, State};
use axum::Json;

use crate::auth::{hash_password, CurrentActor};
use crate::db::backup::{list_backups, run_backup_once};
use crate::db::queries;
use crate::error::AppError;
use crate::models::{
    AdminSettingsUpdateRequest, AdminStatusResponse, AuthUser, BackupTriggerResponse,
    CreateUserRequest, LiveEvent, OutboxClearResponse,
};
use crate::routes::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/admin/status",
    responses(
        (status = 200, description = "Server status, back-sync state, outbox count, backups", body = AdminStatusResponse),
        (status = 403, description = "Owner required")
    )
)]
pub async fn admin_status(
    State(state): State<AppState>,
    actor: CurrentActor,
) -> Result<Json<AdminStatusResponse>, AppError> {
    actor.require_owner()?;

    let pool = state.read_pool.clone();
    let db_path = state.db_path.clone();
    let backup_dir = state.backup_dir.clone();
    let back_sync_default = state.back_sync_default;

    let res = tokio::task::spawn_blocking(move || -> Result<AdminStatusResponse, AppError> {
        let conn = pool.get()?;
        let total_photos = queries::count_total_photos(&conn)?;
        let pending_outbox = queries::count_pending_outbox(&conn)?;
        let back_sync_enabled = queries::is_back_sync_enabled(&conn, back_sync_default)?;
        let db_size_bytes = std::fs::metadata(&db_path).map(|m| m.len() as i64).unwrap_or(0);
        let backups = list_backups(&backup_dir);
        Ok(AdminStatusResponse {
            total_photos,
            db_size_bytes,
            pending_outbox,
            back_sync_enabled,
            backups,
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/settings",
    request_body = AdminSettingsUpdateRequest,
    responses(
        (status = 200, description = "Updated settings", body = AdminStatusResponse),
        (status = 403, description = "Owner required")
    )
)]
pub async fn update_settings(
    State(state): State<AppState>,
    actor: CurrentActor,
    Json(req): Json<AdminSettingsUpdateRequest>,
) -> Result<Json<AdminStatusResponse>, AppError> {
    actor.require_owner()?;

    if let Some(enabled) = req.back_sync_enabled {
        state
            .writer
            .set_setting(
                "back_sync_enabled".to_string(),
                if enabled { "true" } else { "false" }.to_string(),
            )
            .await?;
        state.emit_event(LiveEvent::SettingsUpdated {
            back_sync_enabled: enabled,
        });
    }

    admin_status(State(state), actor).await
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/outbox/clear",
    responses(
        (status = 200, description = "Discarded all pending outbox items", body = OutboxClearResponse),
        (status = 403, description = "Owner required")
    )
)]
pub async fn clear_outbox(
    State(state): State<AppState>,
    actor: CurrentActor,
) -> Result<Json<OutboxClearResponse>, AppError> {
    actor.require_owner()?;
    let cleared = state.writer.clear_pending_outbox().await?;
    Ok(Json(OutboxClearResponse { cleared }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/backup",
    responses(
        (status = 200, description = "Created SQLite VACUUM INTO backup", body = BackupTriggerResponse),
        (status = 403, description = "Owner required")
    )
)]
pub async fn trigger_backup(
    State(state): State<AppState>,
    actor: CurrentActor,
) -> Result<Json<BackupTriggerResponse>, AppError> {
    actor.require_owner()?;
    let db_path = state.db_path.clone();
    let backup_dir = state.backup_dir.clone();
    let retention = state.backup_retention_days;

    let res = tokio::task::spawn_blocking(move || -> Result<BackupTriggerResponse, AppError> {
        let filename = run_backup_once(&db_path, &backup_dir, retention)?;
        let backups = list_backups(&backup_dir);
        Ok(BackupTriggerResponse { filename, backups })
    })
    .await
    .map_err(|e| AppError::Internal(format!("backup task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users",
    responses(
        (status = 200, description = "List household users", body = Vec<AuthUser>),
        (status = 403, description = "Owner required")
    )
)]
pub async fn list_users(
    State(state): State<AppState>,
    actor: CurrentActor,
) -> Result<Json<Vec<AuthUser>>, AppError> {
    actor.require_owner()?;
    let pool = state.read_pool.clone();
    let users = tokio::task::spawn_blocking(move || -> Result<Vec<AuthUser>, AppError> {
        let conn = pool.get()?;
        queries::list_users(&conn)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;
    Ok(Json(users))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/users",
    request_body = CreateUserRequest,
    responses(
        (status = 200, description = "Created household user", body = AuthUser),
        (status = 403, description = "Owner required")
    )
)]
pub async fn create_user(
    State(state): State<AppState>,
    actor: CurrentActor,
    Json(req): Json<CreateUserRequest>,
) -> Result<Json<AuthUser>, AppError> {
    actor.require_owner()?;
    let pw_hash = hash_password(&req.password)?;
    let user = state
        .writer
        .create_user(req.username, req.display_name, req.role, pw_hash, false)
        .await?;
    Ok(Json(user))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{id}",
    params(("id" = i64, Path, description = "User ID")),
    responses(
        (status = 200, description = "Deleted user"),
        (status = 403, description = "Owner required")
    )
)]
pub async fn delete_user(
    State(state): State<AppState>,
    actor: CurrentActor,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    actor.require_owner()?;
    let deleted = state.writer.delete_user(id).await?;
    if !deleted {
        return Err(AppError::NotFound(format!("user {id} not found")));
    }
    Ok(Json(serde_json::json!({ "deleted": true })))
}
