use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

use crate::db::now_ms;
use crate::error::AppError;

fn format_utc_stamp(epoch_ms: i64) -> String {
    let secs = epoch_ms.div_euclid(1000);
    let day_secs = secs.rem_euclid(86_400);
    let hour = day_secs / 3600;
    let minute = (day_secs % 3600) / 60;
    let second = day_secs % 60;

    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}-{hour:02}{minute:02}{second:02}")
}

pub fn list_backups(backup_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("gallery-") && name.ends_with(".db") {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    files.sort();
    files.reverse();
    files
}

/// Runs an online, consistent SQLite `VACUUM INTO` snapshot and prunes backups older than `retention_days`.
pub fn run_backup_once(
    db_path: &Path,
    backup_dir: &Path,
    retention_days: usize,
) -> Result<String, AppError> {
    std::fs::create_dir_all(backup_dir)
        .map_err(|e| AppError::Internal(format!("create backup dir failed: {e}")))?;

    let filename = format!("gallery-{}.db", format_utc_stamp(now_ms()));
    let target = backup_dir.join(&filename);
    if target.exists() {
        let _ = std::fs::remove_file(&target);
    }

    let conn = Connection::open(db_path)?;
    conn.busy_timeout(Duration::from_secs(10))?;
    conn.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;

    let existing = list_backups(backup_dir);
    for old_name in existing.into_iter().skip(retention_days.max(1)) {
        let _ = std::fs::remove_file(backup_dir.join(old_name));
    }

    Ok(filename)
}

pub fn spawn_nightly_backup_task(
    db_path: PathBuf,
    backup_dir: PathBuf,
    retention_days: usize,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
        // First tick fires immediately on startup — skip it so boot stays instant.
        interval.tick().await;
        loop {
            interval.tick().await;
            let db = db_path.clone();
            let dir = backup_dir.clone();
            match tokio::task::spawn_blocking(move || run_backup_once(&db, &dir, retention_days))
                .await
            {
                Ok(Ok(file)) => tracing::info!(backup = %file, "nightly SQLite backup completed"),
                Ok(Err(err)) => tracing::warn!(error = %err, "nightly SQLite backup failed"),
                Err(err) => tracing::warn!(error = %err, "nightly SQLite backup panicked"),
            }
        }
    });
}
