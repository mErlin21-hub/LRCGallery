use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;

use crate::auth::{
    extract_token_from_headers, generate_pairing_code, generate_random_token, hash_password,
    sha256_hex, verify_password, CurrentActor, SESSION_COOKIE_NAME, SESSION_TTL_MS,
};
use crate::db::{now_ms, queries};
use crate::error::AppError;
use crate::models::{
    AuthStatusResponse, DeviceApproveRequest, DeviceCodeRequest, DeviceCodeResponse,
    DevicePollRequest, DevicePollResponse, LoginRequest, SetupOwnerRequest,
};
use crate::routes::AppState;

fn build_session_cookie(token: &str, max_age_secs: i64) -> String {
    format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age={max_age_secs}"
    )
}

fn json_with_cookie<T: serde::Serialize>(
    status: StatusCode,
    cookie: String,
    body: &T,
) -> Result<Response, AppError> {
    let payload = serde_json::to_vec(body)
        .map_err(|e| AppError::Internal(format!("json encode failed: {e}")))?;
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::SET_COOKIE, cookie)
        .body(axum::body::Body::from(payload))
        .map_err(|e| AppError::Internal(format!("response build failed: {e}")))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/status",
    responses(
        (status = 200, description = "Authentication status and active actor", body = AuthStatusResponse)
    )
)]
pub async fn auth_status(actor: CurrentActor) -> Json<AuthStatusResponse> {
    let setup_required = actor.setup_required();
    Json(AuthStatusResponse {
        setup_required,
        auth_enforced: !setup_required,
        user: actor.user().cloned(),
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/setup",
    request_body = SetupOwnerRequest,
    responses(
        (status = 200, description = "Created initial owner account", body = AuthStatusResponse),
        (status = 400, description = "Owner account already exists or invalid input")
    )
)]
pub async fn setup_owner(
    State(state): State<AppState>,
    Json(req): Json<SetupOwnerRequest>,
) -> Result<Response, AppError> {
    let password_hash = hash_password(&req.password)?;
    let user = state
        .writer
        .create_user(
            req.username,
            req.display_name,
            "owner".to_string(),
            password_hash,
            true,
        )
        .await?;

    let raw_token = generate_random_token();
    let token_hash = sha256_hex(&raw_token);
    let expires_at = now_ms() + SESSION_TTL_MS;
    state
        .writer
        .create_session(user.id, token_hash, expires_at)
        .await?;

    let body = AuthStatusResponse {
        setup_required: false,
        auth_enforced: true,
        user: Some(user),
    };
    json_with_cookie(
        StatusCode::OK,
        build_session_cookie(&raw_token, SESSION_TTL_MS / 1000),
        &body,
    )
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Authenticated session", body = AuthStatusResponse),
        (status = 401, description = "Invalid credentials")
    )
)]
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let pool = state.read_pool.clone();
    let username = req.username.trim().to_lowercase();
    let found = tokio::task::spawn_blocking(move || -> Result<Option<(crate::models::AuthUser, String)>, AppError> {
        let conn = pool.get()?;
        queries::find_user_with_hash(&conn, &username)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    let Some((user, pw_hash)) = found else {
        return Err(AppError::Unauthorized("invalid username or password".into()));
    };

    if !verify_password(&req.password, &pw_hash) {
        return Err(AppError::Unauthorized("invalid username or password".into()));
    }

    let raw_token = generate_random_token();
    let token_hash = sha256_hex(&raw_token);
    let expires_at = now_ms() + SESSION_TTL_MS;
    state
        .writer
        .create_session(user.id, token_hash, expires_at)
        .await?;

    let body = AuthStatusResponse {
        setup_required: false,
        auth_enforced: true,
        user: Some(user),
    };
    json_with_cookie(
        StatusCode::OK,
        build_session_cookie(&raw_token, SESSION_TTL_MS / 1000),
        &body,
    )
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    responses(
        (status = 200, description = "Session cleared")
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(raw_token) = extract_token_from_headers(&headers) {
        let _ = state.writer.delete_session(sha256_hex(&raw_token)).await;
    }
    json_with_cookie(
        StatusCode::OK,
        build_session_cookie("", 0),
        &serde_json::json!({ "ok": true }),
    )
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/device/code",
    request_body = DeviceCodeRequest,
    responses(
        (status = 200, description = "Generated 6-digit PIN pairing request for TV clients", body = DeviceCodeResponse)
    )
)]
pub async fn device_code(
    State(state): State<AppState>,
    Json(req): Json<DeviceCodeRequest>,
) -> Result<Json<DeviceCodeResponse>, AppError> {
    let device_code = generate_random_token();
    let token_hash = sha256_hex(&device_code);
    let user_code = generate_pairing_code();
    let expires_in = 600i64;
    let expires_at = now_ms() + expires_in * 1000;

    state
        .writer
        .create_device_pairing(req.device_name, token_hash, user_code.clone(), expires_at)
        .await?;

    Ok(Json(DeviceCodeResponse {
        device_code,
        user_code,
        expires_in,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/device/poll",
    request_body = DevicePollRequest,
    responses(
        (status = 200, description = "Pairing poll status", body = DevicePollResponse)
    )
)]
pub async fn device_poll(
    State(state): State<AppState>,
    Json(req): Json<DevicePollRequest>,
) -> Result<Json<DevicePollResponse>, AppError> {
    let token_hash = sha256_hex(&req.device_code);
    let pool = state.read_pool.clone();
    let now = now_ms();
    let res = tokio::task::spawn_blocking(move || -> Result<Option<(bool, Option<String>)>, AppError> {
        let conn = pool.get()?;
        queries::poll_device_pairing(&conn, &token_hash, now)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    match res {
        None => Ok(Json(DevicePollResponse {
            status: "expired".to_string(),
            token: None,
            role: None,
        })),
        Some((false, _)) => Ok(Json(DevicePollResponse {
            status: "pending".to_string(),
            token: None,
            role: None,
        })),
        Some((true, role)) => Ok(Json(DevicePollResponse {
            status: "approved".to_string(),
            token: Some(req.device_code),
            role,
        })),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/device/approve",
    request_body = DeviceApproveRequest,
    responses(
        (status = 200, description = "Approved TV device pairing"),
        (status = 403, description = "Owner required"),
        (status = 404, description = "Pairing code not found or expired")
    )
)]
pub async fn device_approve(
    State(state): State<AppState>,
    actor: CurrentActor,
    Json(req): Json<DeviceApproveRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    actor.require_owner()?;
    let owner_id = actor
        .user()
        .map(|u| u.id)
        .ok_or_else(|| AppError::BadRequest("create an owner account before pairing TV devices".into()))?;

    let approved = state
        .writer
        .approve_device_pairing(req.user_code, owner_id)
        .await?;
    if !approved {
        return Err(AppError::NotFound("pairing code not found or expired".into()));
    }
    Ok(Json(serde_json::json!({ "approved": true })))
}
