pub mod backup;
pub mod queries;
pub mod writer;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OpenFlags};

use crate::error::AppError;

pub type ReadPool = Pool<SqliteConnectionManager>;

const MIGRATION_0001: &str = include_str!("../../migrations/0001_initial_schema.sql");
const MIGRATION_0002: &str = include_str!("../../migrations/0002_phase3_auth_settings.sql");
const MIGRATION_0003: &str = include_str!("../../migrations/0003_sort_indexes.sql");

pub fn apply_pragmas(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        PRAGMA cache_size = -131072;
        PRAGMA mmap_size = 536870912;
        PRAGMA temp_store = MEMORY;
        ",
    )
}

pub fn init_database(db_path: &Path) -> Result<ReadPool, AppError> {
    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Database(format!("create db dir failed: {e}")))?;
        }
    }

    // Run migrations on an exclusive setup connection first.
    let setup_conn = Connection::open(db_path)?;
    apply_pragmas(&setup_conn)?;
    setup_conn.execute_batch(MIGRATION_0001)?;
    setup_conn.execute_batch(MIGRATION_0002)?;
    setup_conn.execute_batch(MIGRATION_0003)?;
    drop(setup_conn);

    // Build read pool with SQLite pragmas initialized per connection.
    let manager = SqliteConnectionManager::file(db_path)
        .with_flags(
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_URI,
        )
        .with_init(|c| {
            c.execute_batch(
                "
                PRAGMA query_only = ON;
                PRAGMA busy_timeout = 5000;
                PRAGMA cache_size = -131072;
                PRAGMA mmap_size = 536870912;
                PRAGMA temp_store = MEMORY;
                ",
            )
        });

    let pool = Pool::builder().max_size(8).build(manager)?;
    Ok(pool)
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Converts Unix epoch milliseconds to `(year, yyyymm)` in UTC using Howard Hinnant's civil-from-days algorithm.
pub fn epoch_ms_to_year_ym(epoch_ms: i64) -> (i32, i32) {
    let secs = epoch_ms.div_euclid(1000);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    let month = m as i32;
    (year, year * 100 + month)
}

pub fn parse_shutter_sec(shutter: Option<&str>) -> Option<f64> {
    let s = shutter?.trim();
    if s.is_empty() {
        return None;
    }
    let clean = s.trim_end_matches('s').trim();
    if let Some((num, den)) = clean.split_once('/') {
        let n: f64 = num.trim().parse().ok()?;
        let d: f64 = den.trim().parse().ok()?;
        if d > 0.0 {
            Some(n / d)
        } else {
            None
        }
    } else {
        clean.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_date_conversion_and_shutter_parse() {
        // 2026-08-14T12:00:00Z = 1786708800s
        assert_eq!(epoch_ms_to_year_ym(1_786_708_800_000), (2026, 202608));
        // 1999-12-31T23:59:59Z = 946684799s
        assert_eq!(epoch_ms_to_year_ym(946_684_799_000), (1999, 199912));

        assert!((parse_shutter_sec(Some("1/1000")).unwrap() - 0.001).abs() < 1e-9);
        assert!((parse_shutter_sec(Some("2.5s")).unwrap() - 2.5).abs() < 1e-9);
        assert!(parse_shutter_sec(Some("")).is_none());
    }
}
