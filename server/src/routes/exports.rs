use std::collections::HashSet;

use async_zip::tokio::write::ZipFileWriter;
use async_zip::{Compression, ZipEntryBuilder};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::Json;
use tokio_util::io::ReaderStream;

use crate::auth::CurrentActor;
use crate::db::queries::{get_download_info, get_export_items, ExportPhotoRef};
use crate::error::AppError;
use crate::media::{disk_path, MediaTier};
use crate::models::{DownloadQuery, ZipExportRequest};
use crate::routes::AppState;

fn resolve_tier(size: Option<&str>) -> (MediaTier, &'static str, &'static str) {
    match size.unwrap_or("full") {
        "view" => (MediaTier::View, "image/webp", "webp"),
        _ => (MediaTier::Full, "image/jpeg", "jpg"),
    }
}

fn epoch_ms_to_ymd_str(epoch_ms: i64) -> String {
    let secs = epoch_ms.div_euclid(1000);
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
    format!("{year:04}-{m:02}-{d:02}")
}

fn build_export_filename(photo: &ExportPhotoRef, ext: &str) -> String {
    let stem = photo
        .filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&photo.filename);
    let clean_stem: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    format!("{}_{}.{}", epoch_ms_to_ymd_str(photo.captured_at), clean_stem, ext)
}

#[utoipa::path(
    get,
    path = "/api/v1/photos/{id}/download",
    params(
        ("id" = i64, Path, description = "Photo database ID"),
        DownloadQuery
    ),
    responses(
        (status = 200, description = "Downloaded image file"),
        (status = 404, description = "Photo not found")
    )
)]
pub async fn download_photo(
    State(state): State<AppState>,
    actor: CurrentActor,
    Path(id): Path<i64>,
    Query(query): Query<DownloadQuery>,
) -> Result<Response, AppError> {
    actor.require_authenticated()?;
    let pool = state.read_pool.clone();
    let info = tokio::task::spawn_blocking(move || -> Result<Option<ExportPhotoRef>, AppError> {
        let conn = pool.get()?;
        get_download_info(&conn, id)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??
    .ok_or_else(|| AppError::NotFound(format!("photo {id} not found")))?;

    let (tier, mime, ext) = resolve_tier(query.size.as_deref());
    let path = disk_path(&state.media_root, tier, info.id, info.content_rev);
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("media file missing on disk".into()))?;

    let filename = build_export_filename(&info, ext);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(format!("response build failed: {e}")))
}

#[utoipa::path(
    post,
    path = "/api/v1/exports/zip",
    request_body = ZipExportRequest,
    responses(
        (status = 200, description = "Streaming ZIP archive of selected photos"),
        (status = 400, description = "Invalid export selection"),
        (status = 404, description = "No matching photos found")
    )
)]
pub async fn export_zip(
    State(state): State<AppState>,
    actor: CurrentActor,
    Json(req): Json<ZipExportRequest>,
) -> Result<Response, AppError> {
    actor.require_authenticated()?;
    let (tier, _mime, ext) = resolve_tier(req.size.as_deref());
    let pool = state.read_pool.clone();
    let items = tokio::task::spawn_blocking(move || -> Result<Vec<ExportPhotoRef>, AppError> {
        let conn = pool.get()?;
        get_export_items(&conn, &req)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    if items.is_empty() {
        return Err(AppError::NotFound("no matching photos found for export".into()));
    }

    let (client_read, server_write) = tokio::io::duplex(256 * 1024);
    let media_root = state.media_root.clone();

    tokio::spawn(async move {
        let mut writer = ZipFileWriter::with_tokio(server_write);
        let mut used_names: HashSet<String> = HashSet::with_capacity(items.len());

        for item in items {
            let path = disk_path(&media_root, tier, item.id, item.content_rev);
            let Ok(data) = tokio::fs::read(&path).await else {
                continue;
            };

            let base_name = build_export_filename(&item, ext);
            let entry_name = if used_names.insert(base_name.clone()) {
                base_name
            } else {
                let dedup = format!("{}_{}.{}", base_name.trim_end_matches(&format!(".{ext}")), item.id, ext);
                used_names.insert(dedup.clone());
                dedup
            };

            let builder = ZipEntryBuilder::new(entry_name.into(), Compression::Stored);
            if let Err(err) = writer.write_entry_whole(builder, &data).await {
                tracing::warn!(error = %err, "zip stream write aborted");
                return;
            }
        }

        if let Err(err) = writer.close().await {
            tracing::warn!(error = %err, "zip stream close error");
        }
    });

    let stream = ReaderStream::new(client_read);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/zip")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"lrcgallery-export.zip\"",
        )
        .body(Body::from_stream(stream))
        .map_err(|e| AppError::Internal(format!("response build failed: {e}")))
}
