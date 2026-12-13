use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, RwLock};

use lrcgallery_server::config::Config;
use lrcgallery_server::db::backup::spawn_nightly_backup_task;
use lrcgallery_server::db::init_database;
use lrcgallery_server::db::writer::DbWriter;
use lrcgallery_server::media::pipeline::MediaPipeline;
use lrcgallery_server::routes::{build_router, AppState};
use tokio::sync::broadcast;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("lrcgallery_server=info,tower_http=info")),
        )
        .init();

    let cfg = Config::from_env().expect("failed to load configuration");
    std::fs::create_dir_all(&cfg.media_root).expect("failed to create MEDIA_ROOT directory");

    let read_pool = init_database(&cfg.db_path).expect("failed to initialize SQLite database");
    let writer = DbWriter::spawn(&cfg.db_path).expect("failed to start SQLite writer actor");
    let pipeline = MediaPipeline::new(cfg.ingest_workers);
    let (events_tx, _) = broadcast::channel(256);

    spawn_nightly_backup_task(
        cfg.db_path.clone(),
        cfg.backup_dir.clone(),
        cfg.backup_retention_days,
    );

    let state = AppState {
        read_pool,
        writer,
        pipeline,
        db_path: cfg.db_path.clone(),
        media_root: cfg.media_root.clone(),
        backup_dir: cfg.backup_dir.clone(),
        backup_retention_days: cfg.backup_retention_days,
        back_sync_default: cfg.back_sync_default,
        sync_token: Arc::new(cfg.sync_token.clone()),
        max_upload_bytes: cfg.max_upload_bytes,
        write_gen: Arc::new(AtomicU64::new(0)),
        facet_cache: Arc::new(RwLock::new(HashMap::new())),
        web_dist_dir: cfg.web_dist_dir.clone(),
        events_tx,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(cfg.listen_addr)
        .await
        .expect("failed to bind TCP listener");

    tracing::info!(
        addr = %cfg.listen_addr,
        db = %cfg.db_path.display(),
        media = %cfg.media_root.display(),
        workers = cfg.ingest_workers,
        "LRCGallery server listening"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("HTTP server failed");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
}
