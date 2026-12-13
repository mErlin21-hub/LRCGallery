pub mod admin;
pub mod auth;
pub mod curation;
pub mod events;
pub mod exports;
pub mod ingest;
pub mod photos;
pub mod webdav;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{any, delete, get, patch, post};
use axum::{Json, Router};
use tokio::sync::broadcast;
use tower::ServiceExt;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;

use crate::db::writer::DbWriter;
use crate::db::ReadPool;
use crate::error::AppError;
use crate::media::pipeline::MediaPipeline;
use crate::models::{FacetsResponse, LiveEvent};
use crate::openapi::ApiDoc;

pub type FacetCache = Arc<RwLock<HashMap<String, (u64, FacetsResponse)>>>;

#[derive(Clone)]
pub struct AppState {
    pub read_pool: ReadPool,
    pub writer: DbWriter,
    pub pipeline: MediaPipeline,
    pub db_path: PathBuf,
    pub media_root: PathBuf,
    pub backup_dir: PathBuf,
    pub backup_retention_days: usize,
    pub back_sync_default: bool,
    pub sync_token: Arc<String>,
    pub max_upload_bytes: usize,
    pub write_gen: Arc<AtomicU64>,
    pub facet_cache: FacetCache,
    pub web_dist_dir: Option<PathBuf>,
    pub events_tx: broadcast::Sender<LiveEvent>,
}

impl AppState {
    pub fn bump_write_gen(&self) {
        self.write_gen.fetch_add(1, Ordering::Relaxed);
    }

    pub fn emit_event(&self, ev: LiveEvent) {
        let _ = self.events_tx.send(ev);
    }
}

async fn require_sync_token(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let provided = auth_header
        .strip_prefix("Bearer ")
        .or_else(|| auth_header.strip_prefix("bearer "))
        .unwrap_or("");

    if provided.is_empty() || !constant_time_eq(provided.as_bytes(), state.sync_token.as_bytes()) {
        return Err(AppError::Unauthorized("invalid or missing sync bearer token".into()));
    }

    Ok(next.run(req).await)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn openapi_json() -> (StatusCode, Json<utoipa::openapi::OpenApi>) {
    (StatusCode::OK, Json(ApiDoc::openapi()))
}

pub fn build_router(state: AppState) -> Router {
    let ingest_routes = Router::new()
        .route("/health", get(ingest::ingest_health))
        .route("/uuids", get(ingest::ingest_list_uuids))
        .route("/check", post(ingest::ingest_check))
        .route(
            "/photos/{lrc_uuid}",
            post(ingest::ingest_upload_photo).put(ingest::ingest_upload_photo),
        )
        .route(
            "/metadata/batch",
            post(ingest::ingest_metadata_batch).patch(ingest::ingest_metadata_batch),
        )
        .route("/deletions", post(ingest::ingest_deletions))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_sync_token,
        ));

    let sync_outbox_routes = Router::new()
        .route("/outbox", get(ingest::get_sync_outbox))
        .route("/outbox/ack", post(ingest::ack_sync_outbox))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_sync_token,
        ));

    let auth_routes = Router::new()
        .route("/status", get(auth::auth_status))
        .route("/me", get(auth::auth_status))
        .route("/setup", post(auth::setup_owner))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/device/code", post(auth::device_code))
        .route("/device/poll", post(auth::device_poll))
        .route("/device/approve", post(auth::device_approve));

    let admin_routes = Router::new()
        .route("/status", get(admin::admin_status))
        .route("/settings", patch(admin::update_settings).post(admin::update_settings))
        .route("/outbox/clear", post(admin::clear_outbox))
        .route("/backup", post(admin::trigger_backup))
        .route("/users", get(admin::list_users).post(admin::create_user))
        .route("/users/{id}", delete(admin::delete_user));

    let api_routes = Router::new()
        .nest("/ingest", ingest_routes)
        .nest("/sync", sync_outbox_routes)
        .nest("/auth", auth_routes)
        .nest("/admin", admin_routes)
        .route("/health", get(ingest::ingest_health))
        .route("/events", get(events::sse_events))
        .route("/timeline/buckets", get(photos::timeline_buckets))
        .route("/photos", get(photos::list_photos))
        .route("/photos/{id}", get(photos::get_photo))
        .route(
            "/photos/{id}/curation",
            post(curation::update_curation).patch(curation::update_curation),
        )
        .route("/photos/{id}/download", get(exports::download_photo))
        .route("/exports/zip", post(exports::export_zip))
        .route("/facets", get(photos::get_facets))
        .route("/folders", get(photos::list_folders))
        .route("/collections", get(photos::list_collections))
        .route("/openapi.json", get(openapi_json));

    let media_service = tower::ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ))
        .service(ServeDir::new(&state.media_root));

    let api_and_media = Router::new()
        .nest("/api/v1", api_routes)
        .nest_service("/media", media_service)
        .layer(CorsLayer::permissive());

    let mut router = Router::new()
        .merge(api_and_media)
        .route("/webdav", any(webdav::handle_webdav))
        .route("/webdav/", any(webdav::handle_webdav))
        .route("/webdav/{*path}", any(webdav::handle_webdav));

    let spa_service = state.web_dist_dir.as_ref().and_then(|dist_dir| {
        let index_file = dist_dir.join("index.html");
        index_file
            .is_file()
            .then(|| ServeDir::new(dist_dir).fallback(ServeFile::new(index_file)))
    });

    router = router.fallback(move |State(st): State<AppState>, req: Request| {
        let spa_service = spa_service.clone();
        async move {
            if req.uri().path() == "/" && matches!(req.method().as_str(), "OPTIONS" | "PROPFIND") {
                return webdav::handle_webdav(State(st), req).await;
            }
            if let Some(svc) = spa_service {
                return match svc.oneshot(req).await {
                    Ok(resp) => Ok(resp.map(axum::body::Body::new)),
                    Err(infallible) => match infallible {},
                };
            }
            Ok(Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::from("Not found"))
                .unwrap_or_else(|_| Response::new(axum::body::Body::empty())))
        }
    });

    router
        .layer(DefaultBodyLimit::max(state.max_upload_bytes))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
