use argon2::password_hash::rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use sha2::{Digest, Sha256};

use crate::db::{now_ms, queries};
use crate::error::AppError;
use crate::models::AuthUser;
use crate::routes::AppState;

pub const SESSION_COOKIE_NAME: &str = "lrcgallery_session";
pub const SESSION_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;

pub fn hash_password(password: &str) -> Result<String, AppError> {
    if password.len() < 6 {
        return Err(AppError::BadRequest(
            "password must be at least 6 characters".into(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("password hash failed: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn generate_random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn generate_pairing_code() -> String {
    let mut bytes = [0u8; 4];
    OsRng.fill_bytes(&mut bytes);
    let num = u32::from_le_bytes(bytes) % 1_000_000;
    format!("{:03}-{:03}", num / 1000, num % 1000)
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn extract_token_from_headers(headers: &axum::http::HeaderMap) -> Option<String> {
    if let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(tok) = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "))
        {
            let t = tok.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }

    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
                let t = val.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
    }

    None
}

#[derive(Debug, Clone)]
pub enum CurrentActor {
    /// No user accounts exist yet — single-household pre-setup mode.
    PreSetupOwner,
    Authenticated(AuthUser),
    Anonymous,
}

impl CurrentActor {
    pub fn user(&self) -> Option<&AuthUser> {
        match self {
            CurrentActor::Authenticated(u) => Some(u),
            _ => None,
        }
    }

    pub fn is_owner(&self) -> bool {
        match self {
            CurrentActor::PreSetupOwner => true,
            CurrentActor::Authenticated(u) => u.role == "owner",
            CurrentActor::Anonymous => false,
        }
    }

    pub fn setup_required(&self) -> bool {
        matches!(self, CurrentActor::PreSetupOwner)
    }

    pub fn require_authenticated(&self) -> Result<(), AppError> {
        match self {
            CurrentActor::Anonymous => Err(AppError::Unauthorized("authentication required".into())),
            _ => Ok(()),
        }
    }

    pub fn require_owner(&self) -> Result<(), AppError> {
        match self {
            CurrentActor::Anonymous => Err(AppError::Unauthorized("authentication required".into())),
            CurrentActor::Authenticated(u) if u.role != "owner" => {
                Err(AppError::Forbidden("owner role required".into()))
            }
            _ => Ok(()),
        }
    }
}

impl FromRequestParts<AppState> for CurrentActor {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = extract_token_from_headers(&parts.headers);
        let pool = state.read_pool.clone();
        let now = now_ms();

        tokio::task::spawn_blocking(move || -> Result<CurrentActor, AppError> {
            let conn = pool.get()?;
            let user_count = queries::count_users(&conn)?;
            if user_count == 0 {
                return Ok(CurrentActor::PreSetupOwner);
            }
            let Some(raw_tok) = token else {
                return Ok(CurrentActor::Anonymous);
            };
            let hash = sha256_hex(&raw_tok);
            match queries::resolve_session_or_device(&conn, &hash, now)? {
                Some(user) => Ok(CurrentActor::Authenticated(user)),
                None => Ok(CurrentActor::Anonymous),
            }
        })
        .await
        .map_err(|e| AppError::Internal(format!("auth task failed: {e}")))?
    }
}
