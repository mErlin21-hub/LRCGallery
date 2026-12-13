use axum::extract::{Path, Query, State};
use axum::Json;

use crate::auth::CurrentActor;
use crate::db::queries;
use crate::error::AppError;
use crate::models::{
    CollectionItem, FacetsResponse, FolderItem, PhotoDetail, PhotoFilterParams, PhotoPageResponse,
    TimelineBucketsResponse,
};
use crate::routes::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/photos",
    params(PhotoFilterParams),
    responses(
        (status = 200, description = "Keyset-paginated photo list", body = PhotoPageResponse)
    )
)]
pub async fn list_photos(
    State(state): State<AppState>,
    actor: CurrentActor,
    Query(params): Query<PhotoFilterParams>,
) -> Result<Json<PhotoPageResponse>, AppError> {
    actor.require_authenticated()?;
    let pool = state.read_pool.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<PhotoPageResponse, AppError> {
        let conn = pool.get()?;
        queries::list_photos(&conn, &params)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/photos/{id}",
    params(
        ("id" = i64, Path, description = "Photo database ID")
    ),
    responses(
        (status = 200, description = "Full photo metadata and rendition URLs", body = PhotoDetail),
        (status = 404, description = "Photo not found")
    )
)]
pub async fn get_photo(
    State(state): State<AppState>,
    actor: CurrentActor,
    Path(id): Path<i64>,
) -> Result<Json<PhotoDetail>, AppError> {
    actor.require_authenticated()?;
    let pool = state.read_pool.clone();
    let detail = tokio::task::spawn_blocking(move || -> Result<Option<PhotoDetail>, AppError> {
        let conn = pool.get()?;
        queries::get_photo_detail(&conn, id)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    detail
        .map(Json)
        .ok_or_else(|| AppError::NotFound(format!("photo {id} not found")))
}

#[utoipa::path(
    get,
    path = "/api/v1/timeline/buckets",
    params(PhotoFilterParams),
    responses(
        (status = 200, description = "YYYYMM bucket counts for timeline scrubber", body = TimelineBucketsResponse)
    )
)]
pub async fn timeline_buckets(
    State(state): State<AppState>,
    actor: CurrentActor,
    Query(params): Query<PhotoFilterParams>,
) -> Result<Json<TimelineBucketsResponse>, AppError> {
    actor.require_authenticated()?;
    let pool = state.read_pool.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<TimelineBucketsResponse, AppError> {
        let conn = pool.get()?;
        queries::get_timeline_buckets(&conn, &params)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/facets",
    params(PhotoFilterParams),
    responses(
        (status = 200, description = "Dynamic facet counts matching active filters", body = FacetsResponse)
    )
)]
pub async fn get_facets(
    State(state): State<AppState>,
    actor: CurrentActor,
    Query(params): Query<PhotoFilterParams>,
) -> Result<Json<FacetsResponse>, AppError> {
    actor.require_authenticated()?;
    let gen = state.write_gen.load(std::sync::atomic::Ordering::Relaxed);
    let cache_key = serde_json::to_string(&params).unwrap_or_default();

    if let Ok(cache) = state.facet_cache.read() {
        if let Some((cached_gen, cached_res)) = cache.get(&cache_key) {
            if *cached_gen == gen {
                return Ok(Json(cached_res.clone()));
            }
        }
    }

    let pool = state.read_pool.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<FacetsResponse, AppError> {
        let conn = pool.get()?;
        queries::get_facets(&conn, &params)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    if let Ok(mut cache) = state.facet_cache.write() {
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(cache_key, (gen, res.clone()));
    }

    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/folders",
    responses(
        (status = 200, description = "Catalog folders with covers and counts", body = Vec<FolderItem>)
    )
)]
pub async fn list_folders(
    State(state): State<AppState>,
    actor: CurrentActor,
) -> Result<Json<Vec<FolderItem>>, AppError> {
    actor.require_authenticated()?;
    let pool = state.read_pool.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<Vec<FolderItem>, AppError> {
        let conn = pool.get()?;
        queries::list_folders(&conn)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/collections",
    responses(
        (status = 200, description = "Lightroom collections and counts", body = Vec<CollectionItem>)
    )
)]
pub async fn list_collections(
    State(state): State<AppState>,
    actor: CurrentActor,
) -> Result<Json<Vec<CollectionItem>>, AppError> {
    actor.require_authenticated()?;
    let pool = state.read_pool.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<Vec<CollectionItem>, AppError> {
        let conn = pool.get()?;
        queries::list_collections(&conn)
    })
    .await
    .map_err(|e| AppError::Internal(format!("query task failed: {e}")))??;

    Ok(Json(res))
}
