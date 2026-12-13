use axum::extract::{Multipart, Path, Query, State};
use axum::Json;
use bytes::Bytes;

use crate::db::queries::{
    check_manifest, count_total_photos, get_pending_outbox, is_back_sync_enabled,
    list_active_lrc_uuids,
};
use crate::db::writer::UpsertMediaInput;
use crate::error::AppError;
use crate::media::{delete_revision_files, disk_path, url_for, write_atomic, MediaTier};
use crate::models::{
    BatchMetadataRequest, BatchMetadataResponse, DeletionsRequest, DeletionsResponse,
    HealthResponse, IngestMetadata, IngestPhotoResponse, IngestUuidsResponse, LiveEvent,
    ManifestCheckRequest, ManifestCheckResponse, OutboxAckRequest, OutboxAckResponse,
    OutboxQuery, OutboxResponse,
};
use crate::routes::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/ingest/health",
    responses(
        (status = 200, description = "Server health and photo count", body = HealthResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ingest_health(State(state): State<AppState>) -> Result<Json<HealthResponse>, AppError> {
    let pool = state.read_pool.clone();
    let total_photos = tokio::task::spawn_blocking(move || -> Result<i64, AppError> {
        let conn = pool.get()?;
        count_total_photos(&conn)
    })
    .await
    .map_err(|e| AppError::Internal(format!("blocking task failed: {e}")))??;

    Ok(Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        total_photos,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/ingest/check",
    request_body = ManifestCheckRequest,
    responses(
        (status = 200, description = "Manifest diff classification", body = ManifestCheckResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ingest_check(
    State(state): State<AppState>,
    Json(req): Json<ManifestCheckRequest>,
) -> Result<Json<ManifestCheckResponse>, AppError> {
    if req.items.len() > 2000 {
        return Err(AppError::BadRequest(
            "manifest check batch limit is 2000 items".into(),
        ));
    }

    let pool = state.read_pool.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<ManifestCheckResponse, AppError> {
        let conn = pool.get()?;
        check_manifest(&conn, &req.items)
    })
    .await
    .map_err(|e| AppError::Internal(format!("blocking task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/ingest/photos/{lrc_uuid}",
    params(
        ("lrc_uuid" = String, Path, description = "Stable Lightroom Classic photo UUID")
    ),
    responses(
        (status = 200, description = "Uploaded and processed photo", body = IngestPhotoResponse),
        (status = 400, description = "Invalid multipart payload"),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ingest_upload_photo(
    State(state): State<AppState>,
    Path(lrc_uuid): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<IngestPhotoResponse>, AppError> {
    let mut metadata_raw: Option<Bytes> = None;
    let mut image_bytes: Option<Bytes> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart error: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::BadRequest(format!("failed reading field '{name}': {e}")))?;

        match name.as_str() {
            "metadata" => metadata_raw = Some(data),
            "image" => image_bytes = Some(data),
            _ => {}
        }
    }

    let meta_bytes =
        metadata_raw.ok_or_else(|| AppError::BadRequest("missing 'metadata' form field".into()))?;
    let jpeg_bytes =
        image_bytes.ok_or_else(|| AppError::BadRequest("missing 'image' form field".into()))?;

    let mut meta: IngestMetadata = serde_json::from_slice(&meta_bytes)
        .map_err(|e| AppError::BadRequest(format!("invalid metadata JSON: {e}")))?;

    if meta.lrc_uuid.trim().is_empty() {
        meta.lrc_uuid = lrc_uuid.clone();
    } else if meta.lrc_uuid != lrc_uuid {
        return Err(AppError::BadRequest(
            "path lrc_uuid does not match metadata.lrc_uuid".into(),
        ));
    }

    let processed = state.pipeline.process_upload(jpeg_bytes).await?;
    let full_size = processed.full_bytes.len() as i64;
    let full_long_edge = processed.full_long_edge;

    let db_res = state
        .writer
        .upsert_with_media(UpsertMediaInput {
            meta,
            width: processed.width,
            height: processed.height,
            aspect_ratio: processed.aspect_ratio,
            thumbhash: processed.thumbhash,
            dominant_hex: processed.dominant_hex,
            full_long_edge,
            file_size_full: full_size,
        })
        .await?;

    let media_root = state.media_root.clone();
    let photo_id = db_res.photo_id;
    let rev = db_res.content_rev;
    let old_rev = db_res.old_content_rev;

    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        write_atomic(
            &disk_path(&media_root, MediaTier::Full, photo_id, rev),
            &processed.full_bytes,
        )?;
        write_atomic(
            &disk_path(&media_root, MediaTier::View, photo_id, rev),
            &processed.view_bytes,
        )?;
        write_atomic(
            &disk_path(&media_root, MediaTier::Thumb, photo_id, rev),
            &processed.thumb_bytes,
        )?;

        if let Some(prev) = old_rev {
            if prev != rev {
                delete_revision_files(&media_root, photo_id, prev);
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(format!("media disk write panicked: {e}")))??;

    state.bump_write_gen();
    state.emit_event(LiveEvent::PhotoUpserted { id: photo_id });

    Ok(Json(IngestPhotoResponse {
        id: photo_id,
        lrc_uuid,
        content_rev: rev,
        meta_rev: db_res.meta_rev,
        full_long_edge,
        thumb_url: url_for(MediaTier::Thumb, photo_id, rev),
        view_url: url_for(MediaTier::View, photo_id, rev),
        full_url: url_for(MediaTier::Full, photo_id, rev),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/ingest/metadata/batch",
    request_body = BatchMetadataRequest,
    responses(
        (status = 200, description = "Batch metadata update result", body = BatchMetadataResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ingest_metadata_batch(
    State(state): State<AppState>,
    Json(req): Json<BatchMetadataRequest>,
) -> Result<Json<BatchMetadataResponse>, AppError> {
    if req.items.len() > 1000 {
        return Err(AppError::BadRequest(
            "metadata batch limit is 1000 items".into(),
        ));
    }
    let res = state.writer.batch_upsert_metadata(req.items).await?;
    state.bump_write_gen();
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/ingest/deletions",
    request_body = DeletionsRequest,
    responses(
        (status = 200, description = "Soft-deleted photos and cleaned files", body = DeletionsResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ingest_deletions(
    State(state): State<AppState>,
    Json(req): Json<DeletionsRequest>,
) -> Result<Json<DeletionsResponse>, AppError> {
    let deleted_refs = state.writer.soft_delete(req.lrc_uuids).await?;
    let count = deleted_refs.len();
    let media_root = state.media_root.clone();

    tokio::task::spawn_blocking(move || {
        for item in deleted_refs {
            delete_revision_files(&media_root, item.photo_id, item.content_rev);
        }
    })
    .await
    .map_err(|e| AppError::Internal(format!("media cleanup panicked: {e}")))?;

    state.bump_write_gen();
    state.emit_event(LiveEvent::PhotoDeleted { count });

    Ok(Json(DeletionsResponse { deleted: count }))
}

#[utoipa::path(
    get,
    path = "/api/v1/ingest/uuids",
    responses(
        (status = 200, description = "All active non-deleted Lightroom UUIDs indexed on the server", body = IngestUuidsResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ingest_list_uuids(
    State(state): State<AppState>,
) -> Result<Json<IngestUuidsResponse>, AppError> {
    let pool = state.read_pool.clone();
    let lrc_uuids = tokio::task::spawn_blocking(move || -> Result<Vec<String>, AppError> {
        let conn = pool.get()?;
        list_active_lrc_uuids(&conn)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(IngestUuidsResponse { lrc_uuids }))
}

#[utoipa::path(
    get,
    path = "/api/v1/sync/outbox",
    params(OutboxQuery),
    responses(
        (status = 200, description = "Pending curation outbox items (empty when back-sync kill switch is OFF)", body = OutboxResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn get_sync_outbox(
    State(state): State<AppState>,
    Query(query): Query<OutboxQuery>,
) -> Result<Json<OutboxResponse>, AppError> {
    let pool = state.read_pool.clone();
    let default_enabled = state.back_sync_default;
    let after_seq = query.after_seq.unwrap_or(0);
    let limit = query.limit.unwrap_or(100);

    let res = tokio::task::spawn_blocking(move || -> Result<OutboxResponse, AppError> {
        let conn = pool.get()?;
        let enabled = is_back_sync_enabled(&conn, default_enabled)?;
        if !enabled {
            return Ok(OutboxResponse {
                back_sync_enabled: false,
                items: Vec::new(),
            });
        }
        let items = get_pending_outbox(&conn, after_seq, limit)?;
        Ok(OutboxResponse {
            back_sync_enabled: true,
            items,
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/sync/outbox/ack",
    request_body = OutboxAckRequest,
    responses(
        (status = 200, description = "Acknowledged applied outbox items", body = OutboxAckResponse),
        (status = 401, description = "Unauthorized")
    ),
    security(("bearer_auth" = []))
)]
pub async fn ack_sync_outbox(
    State(state): State<AppState>,
    Json(req): Json<OutboxAckRequest>,
) -> Result<Json<OutboxAckResponse>, AppError> {
    let acked = state.writer.ack_outbox(req.seq_ids).await?;
    Ok(Json(OutboxAckResponse { acked }))
}
