use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub listen_addr: SocketAddr,
    pub db_path: PathBuf,
    pub media_root: PathBuf,
    pub sync_token: String,
    pub ingest_workers: usize,
    pub max_upload_bytes: usize,
    pub web_dist_dir: Option<PathBuf>,
    pub backup_dir: PathBuf,
    pub backup_retention_days: usize,
    pub back_sync_default: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let listen_addr: SocketAddr = std::env::var("LISTEN_ADDR")
            .unwrap_or_else(|_| "0.0.0.0:8090".to_string())
            .parse()
            .map_err(|e| format!("Invalid LISTEN_ADDR: {e}"))?;

        let db_path = PathBuf::from(
            std::env::var("DB_PATH").unwrap_or_else(|_| "./data/db/gallery.db".to_string()),
        );
        let media_root = PathBuf::from(
            std::env::var("MEDIA_ROOT").unwrap_or_else(|_| "./data/media".to_string()),
        );
        let sync_token = std::env::var("SYNC_TOKEN")
            .unwrap_or_else(|_| "dev-sync-token".to_string());

        let ingest_workers: usize = std::env::var("INGEST_WORKERS")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0)
            .unwrap_or(2);

        let max_upload_mb: usize = std::env::var("MAX_UPLOAD_MB")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0)
            .unwrap_or(64);

        let web_dist_dir = std::env::var("WEB_DIST_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                ["../web/dist", "./web/dist"]
                    .into_iter()
                    .map(PathBuf::from)
                    .find(|p| p.join("index.html").is_file())
            });

        let backup_dir = std::env::var("BACKUP_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                db_path
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join("backups")
            });

        let backup_retention_days: usize = std::env::var("BACKUP_RETENTION_DAYS")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0)
            .unwrap_or(14);

        let back_sync_default = matches!(
            std::env::var("BACK_SYNC_ENABLED")
                .unwrap_or_else(|_| "false".to_string())
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "1" | "true" | "yes"
        );

        Ok(Self {
            listen_addr,
            db_path,
            media_root,
            sync_token,
            ingest_workers,
            max_upload_bytes: max_upload_mb * 1024 * 1024,
            web_dist_dir,
            backup_dir,
            backup_retention_days,
            back_sync_default,
        })
    }
}
