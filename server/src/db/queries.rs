use std::collections::{HashMap, VecDeque};

use rusqlite::types::Value as SqlValue;
use rusqlite::{params_from_iter, Connection, OptionalExtension};

use crate::error::AppError;
use crate::media::{url_for, MediaTier};
use crate::models::{
    AuthUser, CollectionItem, CollectionRef, FacetBucket, FacetsResponse, FolderItem,
    ManifestCheckItem, ManifestCheckResponse, OutboxItem, PhotoDetail, PhotoFilterParams,
    PhotoPageResponse, PhotoSummary, TimelineBucket, TimelineBucketsResponse, ZipExportRequest,
};

struct FilterSql {
    where_clause: String,
    params: Vec<SqlValue>,
}

fn sanitize_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

fn build_filter_sql(f: &PhotoFilterParams, include_cursor: bool) -> Result<FilterSql, AppError> {
    let mut clauses = vec!["p.is_deleted = 0".to_string()];
    let mut params: Vec<SqlValue> = Vec::new();

    let push = |clauses: &mut Vec<String>, params: &mut Vec<SqlValue>, expr: &str, val: SqlValue| {
        params.push(val);
        clauses.push(expr.replace('?', &format!("?{}", params.len())));
    };

    if let Some(min_r) = f.min_rating {
        push(&mut clauses, &mut params, "p.rating >= ?", SqlValue::Integer(min_r as i64));
    }
    if let Some(max_r) = f.max_rating {
        push(&mut clauses, &mut params, "p.rating <= ?", SqlValue::Integer(max_r as i64));
    }
    if let Some(pf) = f.pick_flag {
        push(&mut clauses, &mut params, "p.pick_flag = ?", SqlValue::Integer(pf as i64));
    }
    if let Some(ref lbl) = f.color_label {
        if !lbl.trim().is_empty() {
            push(&mut clauses, &mut params, "p.color_label = ?", SqlValue::Text(lbl.trim().to_string()));
        }
    }
    if f.fav_only == Some(true) {
        clauses.push("p.family_fav_count > 0".to_string());
    }
    if let Some(year) = f.year {
        push(&mut clauses, &mut params, "p.captured_year = ?", SqlValue::Integer(year as i64));
    }
    if let Some(ym) = f.ym {
        push(&mut clauses, &mut params, "p.captured_ym = ?", SqlValue::Integer(ym as i64));
    }
    if let Some(fid) = f.folder_id {
        push(&mut clauses, &mut params, "p.folder_id = ?", SqlValue::Integer(fid));
    }
    if let Some(cid) = f.collection_id {
        push(
            &mut clauses,
            &mut params,
            "EXISTS (SELECT 1 FROM photo_collections pc WHERE pc.photo_id = p.id AND pc.collection_id = ?)",
            SqlValue::Integer(cid),
        );
    }
    if let Some(cam) = f.camera_id {
        push(&mut clauses, &mut params, "p.camera_id = ?", SqlValue::Integer(cam));
    }
    if let Some(lens) = f.lens_id {
        push(&mut clauses, &mut params, "p.lens_id = ?", SqlValue::Integer(lens));
    }
    if let Some(kw) = f.keyword_id {
        push(
            &mut clauses,
            &mut params,
            "EXISTS (SELECT 1 FROM photo_keywords pk WHERE pk.photo_id = p.id AND pk.keyword_id = ?)",
            SqlValue::Integer(kw),
        );
    }
    if let Some(fmin) = f.focal_min {
        push(&mut clauses, &mut params, "p.focal_length_mm >= ?", SqlValue::Real(fmin));
    }
    if let Some(fmax) = f.focal_max {
        push(&mut clauses, &mut params, "p.focal_length_mm <= ?", SqlValue::Real(fmax));
    }
    if let Some(imin) = f.iso_min {
        push(&mut clauses, &mut params, "p.iso >= ?", SqlValue::Integer(imin as i64));
    }
    if let Some(imax) = f.iso_max {
        push(&mut clauses, &mut params, "p.iso <= ?", SqlValue::Integer(imax as i64));
    }
    if let Some(ref raw_q) = f.q {
        if let Some(fts) = sanitize_fts_query(raw_q) {
            push(
                &mut clauses,
                &mut params,
                "p.id IN (SELECT rowid FROM photos_fts WHERE photos_fts MATCH ?)",
                SqlValue::Text(fts),
            );
        }
    }

    if include_cursor {
        if let Some(ref cursor) = f.cursor {
            let (ts_str, id_str) = cursor
                .split_once(':')
                .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
            let ts: i64 = ts_str
                .parse()
                .map_err(|_| AppError::BadRequest("invalid cursor timestamp".into()))?;
            let id: i64 = id_str
                .parse()
                .map_err(|_| AppError::BadRequest("invalid cursor id".into()))?;
            params.push(SqlValue::Integer(ts));
            let p1 = params.len();
            params.push(SqlValue::Integer(id));
            let p2 = params.len();
            clauses.push(format!(
                "(p.captured_at < ?{p1} OR (p.captured_at = ?{p1} AND p.id < ?{p2}))"
            ));
        }
    }

    Ok(FilterSql {
        where_clause: clauses.join(" AND "),
        params,
    })
}

pub fn check_manifest(
    conn: &Connection,
    items: &[ManifestCheckItem],
) -> Result<ManifestCheckResponse, AppError> {
    let mut existing_map: HashMap<String, (Option<String>, Option<String>)> =
        HashMap::with_capacity(items.len());

    for chunk in items.chunks(400) {
        let placeholders = (1..=chunk.len())
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT lrc_uuid, develop_hash, meta_hash FROM photos WHERE is_deleted = 0 AND lrc_uuid IN ({placeholders})"
        );
        let mut stmt = conn.prepare(&sql)?;
        let params: Vec<SqlValue> = chunk
            .iter()
            .map(|it| SqlValue::Text(it.lrc_uuid.clone()))
            .collect();
        let rows = stmt.query_map(params_from_iter(params), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        for row in rows {
            let (uuid, dhash, mhash) = row?;
            existing_map.insert(uuid, (dhash, mhash));
        }
    }

    let mut need_upload = Vec::new();
    let mut need_metadata = Vec::new();
    let mut up_to_date = Vec::new();

    for item in items {
        match existing_map.get(&item.lrc_uuid) {
            None => need_upload.push(item.lrc_uuid.clone()),
            Some((cur_dev, cur_meta)) => {
                if item.develop_hash.is_some() && *cur_dev != item.develop_hash {
                    need_upload.push(item.lrc_uuid.clone());
                } else if item.meta_hash.is_some() && *cur_meta != item.meta_hash {
                    need_metadata.push(item.lrc_uuid.clone());
                } else {
                    up_to_date.push(item.lrc_uuid.clone());
                }
            }
        }
    }

    Ok(ManifestCheckResponse {
        need_upload,
        need_metadata,
        up_to_date,
    })
}

pub fn count_total_photos(conn: &Connection) -> Result<i64, AppError> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM photos WHERE is_deleted = 0",
        [],
        |r| r.get(0),
    )?;
    Ok(count)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PhotoSort {
    DateDesc,
    DateAsc,
    UpdatedDesc,
    RatingDesc,
    Random,
}

impl PhotoSort {
    fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            None | Some("") | Some("date_desc") | Some("captured_desc") => Self::DateDesc,
            Some("date_asc") | Some("captured_asc") => Self::DateAsc,
            Some("updated_desc") | Some("recent_update") => Self::UpdatedDesc,
            Some("rating_desc") => Self::RatingDesc,
            Some("random") | Some("shuffle") => Self::Random,
            _ => Self::DateDesc,
        }
    }
}

pub fn list_photos(
    conn: &Connection,
    filters: &PhotoFilterParams,
) -> Result<PhotoPageResponse, AppError> {
    let limit = filters.limit.unwrap_or(100).clamp(1, 500);
    let sort = PhotoSort::parse(filters.sort.as_deref());
    let is_random = sort == PhotoSort::Random;
    let mut sql_filter = build_filter_sql(filters, false)?;
    if is_random && filters.pick_flag.is_none() {
        sql_filter.where_clause.push_str(" AND p.pick_flag != -1");
    }

    if let Some(ref cursor) = filters.cursor {
        match sort {
            PhotoSort::DateDesc => {
                let (ts_str, id_str) = cursor
                    .split_once(':')
                    .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
                let ts: i64 = ts_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor timestamp".into()))?;
                let id: i64 = id_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor id".into()))?;
                sql_filter.params.push(SqlValue::Integer(ts));
                let p1 = sql_filter.params.len();
                sql_filter.params.push(SqlValue::Integer(id));
                let p2 = sql_filter.params.len();
                sql_filter.where_clause.push_str(&format!(
                    " AND (p.captured_at < ?{p1} OR (p.captured_at = ?{p1} AND p.id < ?{p2}))"
                ));
            }
            PhotoSort::DateAsc => {
                let (ts_str, id_str) = cursor
                    .split_once(':')
                    .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
                let ts: i64 = ts_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor timestamp".into()))?;
                let id: i64 = id_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor id".into()))?;
                sql_filter.params.push(SqlValue::Integer(ts));
                let p1 = sql_filter.params.len();
                sql_filter.params.push(SqlValue::Integer(id));
                let p2 = sql_filter.params.len();
                sql_filter.where_clause.push_str(&format!(
                    " AND (p.captured_at > ?{p1} OR (p.captured_at = ?{p1} AND p.id > ?{p2}))"
                ));
            }
            PhotoSort::UpdatedDesc => {
                let (ts_str, id_str) = cursor
                    .split_once(':')
                    .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
                let ts: i64 = ts_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor timestamp".into()))?;
                let id: i64 = id_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor id".into()))?;
                sql_filter.params.push(SqlValue::Integer(ts));
                let p1 = sql_filter.params.len();
                sql_filter.params.push(SqlValue::Integer(id));
                let p2 = sql_filter.params.len();
                sql_filter.where_clause.push_str(&format!(
                    " AND (p.updated_at < ?{p1} OR (p.updated_at = ?{p1} AND p.id < ?{p2}))"
                ));
            }
            PhotoSort::RatingDesc => {
                let mut parts = cursor.splitn(3, ':');
                let r_str = parts
                    .next()
                    .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
                let ts_str = parts
                    .next()
                    .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
                let id_str = parts
                    .next()
                    .ok_or_else(|| AppError::BadRequest("invalid cursor format".into()))?;
                let rating: i64 = r_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor rating".into()))?;
                let ts: i64 = ts_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor timestamp".into()))?;
                let id: i64 = id_str
                    .parse()
                    .map_err(|_| AppError::BadRequest("invalid cursor id".into()))?;
                sql_filter.params.push(SqlValue::Integer(rating));
                let p1 = sql_filter.params.len();
                sql_filter.params.push(SqlValue::Integer(ts));
                let p2 = sql_filter.params.len();
                sql_filter.params.push(SqlValue::Integer(id));
                let p3 = sql_filter.params.len();
                sql_filter.where_clause.push_str(&format!(
                    " AND (p.rating < ?{p1} OR (p.rating = ?{p1} AND (p.captured_at < ?{p2} OR (p.captured_at = ?{p2} AND p.id < ?{p3}))))"
                ));
            }
            PhotoSort::Random => {}
        }
    }

    let query_limit = if is_random {
        (limit * 4).clamp(limit, 1500)
    } else {
        limit + 1
    };
    sql_filter
        .params
        .push(SqlValue::Integer(query_limit as i64));
    let limit_idx = sql_filter.params.len();

    let order_clause = match sort {
        PhotoSort::DateDesc => "p.captured_at DESC, p.id DESC",
        PhotoSort::DateAsc => "p.captured_at ASC, p.id ASC",
        PhotoSort::UpdatedDesc => "p.updated_at DESC, p.id DESC",
        PhotoSort::RatingDesc => "p.rating DESC, p.captured_at DESC, p.id DESC",
        PhotoSort::Random => "RANDOM()",
    };

    let sql = format!(
        "SELECT p.id, p.lrc_uuid, p.content_rev, p.meta_rev, p.captured_at,
                p.width, p.height, p.aspect_ratio, p.thumbhash, p.dominant_hex,
                p.rating, p.pick_flag, p.color_label, p.family_fav_count,
                p.folder_id, p.updated_at
         FROM photos p
         WHERE {}
         ORDER BY {}
         LIMIT ?{limit_idx}",
        sql_filter.where_clause, order_clause
    );

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(sql_filter.params), |r| {
        let id: i64 = r.get(0)?;
        let content_rev: i64 = r.get(2)?;
        let folder_id: Option<i64> = r.get(14)?;
        let updated_at: i64 = r.get(15)?;
        Ok((
            folder_id,
            updated_at,
            PhotoSummary {
                id,
                lrc_uuid: r.get(1)?,
                content_rev,
                meta_rev: r.get(3)?,
                captured_at: r.get(4)?,
                width: r.get(5)?,
                height: r.get(6)?,
                aspect_ratio: r.get(7)?,
                thumbhash: r.get(8)?,
                dominant_hex: r.get(9)?,
                rating: r.get(10)?,
                pick_flag: r.get(11)?,
                color_label: r.get(12)?,
                family_fav_count: r.get(13)?,
                thumb_url: url_for(MediaTier::Thumb, id, content_rev),
                view_url: url_for(MediaTier::View, id, content_rev),
                full_url: url_for(MediaTier::Full, id, content_rev),
            },
        ))
    })?;

    let (items, next_cursor) = if is_random {
        let mut bucket_index: HashMap<Option<i64>, usize> = HashMap::new();
        let mut buckets: Vec<VecDeque<PhotoSummary>> = Vec::new();
        for row in rows {
            let (folder_id, _updated_at, photo) = row?;
            if let Some(&idx) = bucket_index.get(&folder_id) {
                buckets[idx].push_back(photo);
            } else {
                let idx = buckets.len();
                bucket_index.insert(folder_id, idx);
                let mut q = VecDeque::new();
                q.push_back(photo);
                buckets.push(q);
            }
        }

        let mut interleaved = Vec::with_capacity(limit);
        let mut cursor_bucket = 0;
        let mut empty_streak = 0;
        while interleaved.len() < limit && !buckets.is_empty() && empty_streak < buckets.len() {
            if let Some(photo) = buckets[cursor_bucket].pop_front() {
                interleaved.push(photo);
                empty_streak = 0;
            } else {
                empty_streak += 1;
            }
            cursor_bucket = (cursor_bucket + 1) % buckets.len();
        }
        (interleaved, None)
    } else {
        let mut list = Vec::with_capacity(limit + 1);
        for row in rows {
            let (_folder_id, updated_at, photo) = row?;
            list.push((updated_at, photo));
        }
        let cursor = if list.len() > limit {
            list.truncate(limit);
            list.last().map(|(updated_at, p)| match sort {
                PhotoSort::UpdatedDesc => format!("{updated_at}:{}", p.id),
                PhotoSort::RatingDesc => format!("{}:{}:{}", p.rating, p.captured_at, p.id),
                PhotoSort::DateDesc | PhotoSort::DateAsc | PhotoSort::Random => {
                    format!("{}:{}", p.captured_at, p.id)
                }
            })
        } else {
            None
        };
        (list.into_iter().map(|(_, p)| p).collect(), cursor)
    };

    Ok(PhotoPageResponse { items, next_cursor })
}

pub fn get_photo_detail(conn: &Connection, photo_id: i64) -> Result<Option<PhotoDetail>, AppError> {
    let row = conn
        .query_row(
            "SELECT p.id, p.lrc_uuid, p.content_rev, p.meta_rev, p.captured_at,
                    p.captured_year, p.captured_ym, p.width, p.height, p.aspect_ratio,
                    p.thumbhash, p.dominant_hex, p.rating, p.pick_flag, p.color_label,
                    p.family_fav_count, p.folder_id, f.path, f.name,
                    c.make, c.model, l.name,
                    p.focal_length_mm, p.aperture, p.shutter_speed, p.iso,
                    p.gps_lat, p.gps_lon, p.location_city, p.location_country,
                    p.filename, p.title, p.caption, p.full_long_edge, p.file_size_full
             FROM photos p
             LEFT JOIN folders f ON f.id = p.folder_id
             LEFT JOIN cameras c ON c.id = p.camera_id
             LEFT JOIN lenses l ON l.id = p.lens_id
             WHERE p.id = ?1 AND p.is_deleted = 0",
            [photo_id],
            |r| {
                let id: i64 = r.get(0)?;
                let content_rev: i64 = r.get(2)?;
                Ok(PhotoDetail {
                    id,
                    lrc_uuid: r.get(1)?,
                    content_rev,
                    meta_rev: r.get(3)?,
                    captured_at: r.get(4)?,
                    captured_year: r.get(5)?,
                    captured_ym: r.get(6)?,
                    width: r.get(7)?,
                    height: r.get(8)?,
                    aspect_ratio: r.get(9)?,
                    thumbhash: r.get(10)?,
                    dominant_hex: r.get(11)?,
                    rating: r.get(12)?,
                    pick_flag: r.get(13)?,
                    color_label: r.get(14)?,
                    family_fav_count: r.get(15)?,
                    folder_id: r.get(16)?,
                    folder_path: r.get(17)?,
                    folder_name: r.get(18)?,
                    camera_make: r.get(19)?,
                    camera_model: r.get(20)?,
                    lens: r.get(21)?,
                    focal_length_mm: r.get(22)?,
                    aperture: r.get(23)?,
                    shutter_speed: r.get(24)?,
                    iso: r.get(25)?,
                    gps_lat: r.get(26)?,
                    gps_lon: r.get(27)?,
                    location_city: r.get(28)?,
                    location_country: r.get(29)?,
                    filename: r.get(30)?,
                    title: r.get(31)?,
                    caption: r.get(32)?,
                    full_long_edge: r.get(33)?,
                    file_size_full: r.get(34)?,
                    collections: Vec::new(),
                    keywords: Vec::new(),
                    thumb_url: url_for(MediaTier::Thumb, id, content_rev),
                    view_url: url_for(MediaTier::View, id, content_rev),
                    full_url: url_for(MediaTier::Full, id, content_rev),
                })
            },
        )
        .optional()?;

    let Some(mut detail) = row else {
        return Ok(None);
    };

    let mut col_stmt = conn.prepare(
        "SELECT c.lrc_id, c.name, c.is_smart
         FROM collections c
         JOIN photo_collections pc ON pc.collection_id = c.id
         WHERE pc.photo_id = ?1
         ORDER BY c.name",
    )?;
    detail.collections = col_stmt
        .query_map([photo_id], |r| {
            Ok(CollectionRef {
                lrc_id: r.get(0)?,
                name: r.get(1)?,
                is_smart: r.get::<_, i32>(2)? != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut kw_stmt = conn.prepare(
        "SELECT k.full_path
         FROM keywords k
         JOIN photo_keywords pk ON pk.keyword_id = k.id
         WHERE pk.photo_id = ?1
         ORDER BY k.full_path",
    )?;
    detail.keywords = kw_stmt
        .query_map([photo_id], |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Some(detail))
}

pub fn get_timeline_buckets(
    conn: &Connection,
    filters: &PhotoFilterParams,
) -> Result<TimelineBucketsResponse, AppError> {
    let f = build_filter_sql(filters, false)?;
    let sql = format!(
        "SELECT p.captured_ym, COUNT(*)
         FROM photos p
         WHERE {}
         GROUP BY p.captured_ym
         ORDER BY p.captured_ym DESC",
        f.where_clause
    );
    let mut stmt = conn.prepare(&sql)?;
    let buckets = stmt
        .query_map(params_from_iter(f.params), |r| {
            Ok(TimelineBucket {
                ym: r.get(0)?,
                count: r.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TimelineBucketsResponse { buckets })
}

fn load_folder_labels(conn: &Connection) -> Result<HashMap<i64, (String, String)>, AppError> {
    let mut stmt = conn.prepare("SELECT id, path, name FROM folders")?;
    let mut map = HashMap::new();
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        map.insert(r.get(0)?, (r.get(1)?, r.get(2)?));
    }
    Ok(map)
}

fn load_camera_labels(conn: &Connection) -> Result<HashMap<i64, (String, String)>, AppError> {
    let mut stmt = conn.prepare("SELECT id, make, model FROM cameras")?;
    let mut map = HashMap::new();
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let make: String = r.get(1)?;
        let model: String = r.get(2)?;
        let label = if make.is_empty() || model.to_lowercase().starts_with(&make.to_lowercase()) {
            model.clone()
        } else {
            format!("{make} {model}")
        };
        map.insert(r.get(0)?, (model, label));
    }
    Ok(map)
}

fn load_lens_labels(conn: &Connection) -> Result<HashMap<i64, String>, AppError> {
    let mut stmt = conn.prepare("SELECT id, name FROM lenses")?;
    let mut map = HashMap::new();
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        map.insert(r.get(0)?, r.get(1)?);
    }
    Ok(map)
}

fn query_facet_buckets<F>(
    conn: &Connection,
    sql: &str,
    params: &[SqlValue],
    mapper: F,
) -> Result<Vec<FacetBucket>, AppError>
where
    F: FnMut(&rusqlite::Row<'_>) -> Result<FacetBucket, rusqlite::Error>,
{
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params_from_iter(params.iter().cloned()), mapper)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_facets(conn: &Connection, filters: &PhotoFilterParams) -> Result<FacetsResponse, AppError> {
    let f = build_filter_sql(filters, false)?;
    let w = &f.where_clause;
    let p = &f.params;

    // Single pass over covering index `idx_photos_facets` for 6 facet dimensions + total
    let mut total: i64 = 0;
    let mut year_counts: HashMap<i32, i64> = HashMap::new();
    let mut folder_counts: HashMap<i64, i64> = HashMap::new();
    let mut camera_counts: HashMap<i64, i64> = HashMap::new();
    let mut lens_counts: HashMap<i64, i64> = HashMap::new();
    let mut rating_counts: HashMap<i32, i64> = HashMap::new();
    let mut color_counts: HashMap<String, i64> = HashMap::new();

    {
        let sql = format!(
            "SELECT p.captured_year, p.folder_id, p.camera_id, p.lens_id, p.rating, p.color_label
             FROM photos p WHERE {w}"
        );
        let mut stmt = conn.prepare(&sql)?;
        let mut rows = stmt.query(params_from_iter(p.iter().cloned()))?;
        while let Some(r) = rows.next()? {
            total += 1;
            let yr: i32 = r.get(0)?;
            *year_counts.entry(yr).or_insert(0) += 1;
            if let Some(fid) = r.get::<_, Option<i64>>(1)? {
                *folder_counts.entry(fid).or_insert(0) += 1;
            }
            if let Some(cid) = r.get::<_, Option<i64>>(2)? {
                *camera_counts.entry(cid).or_insert(0) += 1;
            }
            if let Some(lid) = r.get::<_, Option<i64>>(3)? {
                *lens_counts.entry(lid).or_insert(0) += 1;
            }
            let rt: i32 = r.get(4)?;
            *rating_counts.entry(rt).or_insert(0) += 1;
            if let Some(lbl) = r.get::<_, Option<String>>(5)? {
                if !lbl.is_empty() {
                    *color_counts.entry(lbl).or_insert(0) += 1;
                }
            }
        }
    }

    let mut years: Vec<FacetBucket> = year_counts
        .into_iter()
        .map(|(y, count)| FacetBucket {
            id: Some(y as i64),
            value: y.to_string(),
            label: y.to_string(),
            count,
        })
        .collect();
    years.sort_by(|a, b| b.id.cmp(&a.id));

    let folder_labels = if folder_counts.is_empty() {
        HashMap::new()
    } else {
        load_folder_labels(conn)?
    };
    let mut folders: Vec<FacetBucket> = folder_counts
        .into_iter()
        .filter_map(|(id, count)| {
            folder_labels.get(&id).map(|(path, name)| FacetBucket {
                id: Some(id),
                value: path.clone(),
                label: name.clone(),
                count,
            })
        })
        .collect();
    folders.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
    folders.truncate(50);

    let camera_labels = if camera_counts.is_empty() {
        HashMap::new()
    } else {
        load_camera_labels(conn)?
    };
    let mut cameras: Vec<FacetBucket> = camera_counts
        .into_iter()
        .filter_map(|(id, count)| {
            camera_labels.get(&id).map(|(model, label)| FacetBucket {
                id: Some(id),
                value: model.clone(),
                label: label.clone(),
                count,
            })
        })
        .collect();
    cameras.sort_by(|a, b| b.count.cmp(&a.count));

    let lens_labels = if lens_counts.is_empty() {
        HashMap::new()
    } else {
        load_lens_labels(conn)?
    };
    let mut lenses: Vec<FacetBucket> = lens_counts
        .into_iter()
        .filter_map(|(id, count)| {
            lens_labels.get(&id).map(|name| FacetBucket {
                id: Some(id),
                value: name.clone(),
                label: name.clone(),
                count,
            })
        })
        .collect();
    lenses.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));
    lenses.truncate(50);

    let mut ratings: Vec<FacetBucket> = rating_counts
        .into_iter()
        .map(|(rating, count)| FacetBucket {
            id: Some(rating as i64),
            value: rating.to_string(),
            label: format!("{rating} Stars"),
            count,
        })
        .collect();
    ratings.sort_by(|a, b| b.id.cmp(&a.id));

    let mut color_labels: Vec<FacetBucket> = color_counts
        .into_iter()
        .map(|(lbl, count)| FacetBucket {
            id: None,
            value: lbl.clone(),
            label: lbl,
            count,
        })
        .collect();
    color_labels.sort_by(|a, b| b.count.cmp(&a.count));

    let is_unfiltered = p.is_empty() && w == "p.is_deleted = 0";

    let collections = if is_unfiltered {
        query_facet_buckets(
            conn,
            "SELECT c.id, c.lrc_id, c.name, COUNT(*) AS cnt
             FROM photo_collections pc
             JOIN collections c ON c.id = pc.collection_id
             GROUP BY c.id ORDER BY cnt DESC, c.name ASC LIMIT 50",
            &[],
            |r| {
                Ok(FacetBucket {
                    id: Some(r.get(0)?),
                    value: r.get(1)?,
                    label: r.get(2)?,
                    count: r.get(3)?,
                })
            },
        )?
    } else {
        query_facet_buckets(
            conn,
            &format!(
                "SELECT c.id, c.lrc_id, c.name, COUNT(*) AS cnt
                 FROM photos p
                 JOIN photo_collections pc ON pc.photo_id = p.id
                 JOIN collections c ON c.id = pc.collection_id
                 WHERE {w}
                 GROUP BY c.id ORDER BY cnt DESC, c.name ASC LIMIT 50"
            ),
            p,
            |r| {
                Ok(FacetBucket {
                    id: Some(r.get(0)?),
                    value: r.get(1)?,
                    label: r.get(2)?,
                    count: r.get(3)?,
                })
            },
        )?
    };

    let keywords = if is_unfiltered {
        query_facet_buckets(
            conn,
            "SELECT k.id, k.full_path, k.name, COUNT(*) AS cnt
             FROM photo_keywords pk
             JOIN keywords k ON k.id = pk.keyword_id
             GROUP BY k.id ORDER BY cnt DESC, k.name ASC LIMIT 50",
            &[],
            |r| {
                Ok(FacetBucket {
                    id: Some(r.get(0)?),
                    value: r.get(1)?,
                    label: r.get(2)?,
                    count: r.get(3)?,
                })
            },
        )?
    } else {
        query_facet_buckets(
            conn,
            &format!(
                "SELECT k.id, k.full_path, k.name, COUNT(*) AS cnt
                 FROM photos p
                 JOIN photo_keywords pk ON pk.photo_id = p.id
                 JOIN keywords k ON k.id = pk.keyword_id
                 WHERE {w}
                 GROUP BY k.id ORDER BY cnt DESC, k.name ASC LIMIT 50"
            ),
            p,
            |r| {
                Ok(FacetBucket {
                    id: Some(r.get(0)?),
                    value: r.get(1)?,
                    label: r.get(2)?,
                    count: r.get(3)?,
                })
            },
        )?
    };

    Ok(FacetsResponse {
        total,
        years,
        folders,
        collections,
        cameras,
        lenses,
        ratings,
        color_labels,
        keywords,
    })
}

pub fn list_folders(conn: &Connection) -> Result<Vec<FolderItem>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.path, f.name, f.year, f.photo_count, p.id, p.content_rev, p.thumbhash
         FROM folders f
         LEFT JOIN photos p ON p.id = f.cover_id AND p.is_deleted = 0
         WHERE f.photo_count > 0
         ORDER BY f.year DESC, f.path DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        let cover_id: Option<i64> = r.get(5)?;
        let cover_rev: Option<i64> = r.get(6)?;
        Ok(FolderItem {
            id: r.get(0)?,
            path: r.get(1)?,
            name: r.get(2)?,
            year: r.get(3)?,
            photo_count: r.get(4)?,
            cover_thumb_url: match (cover_id, cover_rev) {
                (Some(id), Some(rev)) => Some(url_for(MediaTier::Thumb, id, rev)),
                _ => None,
            },
            cover_thumbhash: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_collections(conn: &Connection) -> Result<Vec<CollectionItem>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.lrc_id, c.name, c.is_smart, COUNT(p.id) AS cnt
         FROM collections c
         JOIN photo_collections pc ON pc.collection_id = c.id
         JOIN photos p ON p.id = pc.photo_id AND p.is_deleted = 0
         GROUP BY c.id
         ORDER BY c.name ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CollectionItem {
            id: r.get(0)?,
            lrc_id: r.get(1)?,
            name: r.get(2)?,
            is_smart: r.get::<_, i32>(3)? != 0,
            photo_count: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

#[derive(Debug, Clone)]
pub struct ExportPhotoRef {
    pub id: i64,
    pub content_rev: i64,
    pub captured_at: i64,
    pub filename: String,
}

pub fn get_download_info(
    conn: &Connection,
    photo_id: i64,
) -> Result<Option<ExportPhotoRef>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, content_rev, captured_at, filename FROM photos WHERE id = ?1 AND is_deleted = 0",
            [photo_id],
            |r| {
                Ok(ExportPhotoRef {
                    id: r.get(0)?,
                    content_rev: r.get(1)?,
                    captured_at: r.get(2)?,
                    filename: r.get(3)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

pub fn get_export_items(
    conn: &Connection,
    req: &ZipExportRequest,
) -> Result<Vec<ExportPhotoRef>, AppError> {
    const MAX_EXPORT: usize = 2000;

    if let Some(ref ids) = req.photo_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let capped: Vec<i64> = ids.iter().copied().take(MAX_EXPORT).collect();
        let mut results = Vec::with_capacity(capped.len());
        for chunk in capped.chunks(400) {
            let placeholders = (1..=chunk.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "SELECT id, content_rev, captured_at, filename
                 FROM photos WHERE is_deleted = 0 AND id IN ({placeholders})
                 ORDER BY captured_at DESC, id DESC"
            );
            let mut stmt = conn.prepare(&sql)?;
            let params: Vec<SqlValue> = chunk.iter().map(|&id| SqlValue::Integer(id)).collect();
            let rows = stmt.query_map(params_from_iter(params), |r| {
                Ok(ExportPhotoRef {
                    id: r.get(0)?,
                    content_rev: r.get(1)?,
                    captured_at: r.get(2)?,
                    filename: r.get(3)?,
                })
            })?;
            for row in rows {
                results.push(row?);
            }
        }
        return Ok(results);
    }

    if let Some(folder_id) = req.folder_id {
        let mut stmt = conn.prepare(
            "SELECT id, content_rev, captured_at, filename
             FROM photos WHERE is_deleted = 0 AND folder_id = ?1
             ORDER BY captured_at ASC, id ASC LIMIT ?2",
        )?;
        let rows = stmt.query_map([folder_id, MAX_EXPORT as i64], |r| {
            Ok(ExportPhotoRef {
                id: r.get(0)?,
                content_rev: r.get(1)?,
                captured_at: r.get(2)?,
                filename: r.get(3)?,
            })
        })?;
        return Ok(rows.collect::<Result<Vec<_>, _>>()?);
    }

    if let Some(collection_id) = req.collection_id {
        let mut stmt = conn.prepare(
            "SELECT p.id, p.content_rev, p.captured_at, p.filename
             FROM photos p
             JOIN photo_collections pc ON pc.photo_id = p.id
             WHERE p.is_deleted = 0 AND pc.collection_id = ?1
             ORDER BY p.captured_at ASC, p.id ASC LIMIT ?2",
        )?;
        let rows = stmt.query_map([collection_id, MAX_EXPORT as i64], |r| {
            Ok(ExportPhotoRef {
                id: r.get(0)?,
                content_rev: r.get(1)?,
                captured_at: r.get(2)?,
                filename: r.get(3)?,
            })
        })?;
        return Ok(rows.collect::<Result<Vec<_>, _>>()?);
    }

    Err(AppError::BadRequest(
        "specify photo_ids, folder_id, or collection_id for ZIP export".into(),
    ))
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    let val = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()?;
    Ok(val)
}

pub fn is_back_sync_enabled(conn: &Connection, default_enabled: bool) -> Result<bool, AppError> {
    match get_setting(conn, "back_sync_enabled")? {
        Some(v) => Ok(v == "true" || v == "1"),
        None => Ok(default_enabled),
    }
}

pub fn count_users(conn: &Connection) -> Result<i64, AppError> {
    let cnt: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    Ok(cnt)
}

pub fn find_user_with_hash(
    conn: &Connection,
    username: &str,
) -> Result<Option<(AuthUser, String)>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, username, display_name, role, password_hash FROM users WHERE username = ?1",
            [username.trim()],
            |r| {
                Ok((
                    AuthUser {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        display_name: r.get(2)?,
                        role: r.get(3)?,
                    },
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .optional()?;
    Ok(row)
}

pub fn list_users(conn: &Connection) -> Result<Vec<AuthUser>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, username, display_name, role FROM users ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(AuthUser {
            id: r.get(0)?,
            username: r.get(1)?,
            display_name: r.get(2)?,
            role: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn resolve_session_or_device(
    conn: &Connection,
    token_hash: &str,
    now: i64,
) -> Result<Option<AuthUser>, AppError> {
    let session_user = conn
        .query_row(
            "SELECT u.id, u.username, u.display_name, u.role
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.expires_at > ?2",
            rusqlite::params![token_hash, now],
            |r| {
                Ok(AuthUser {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    role: r.get(3)?,
                })
            },
        )
        .optional()?;

    if session_user.is_some() {
        return Ok(session_user);
    }

    let device_user = conn
        .query_row(
            "SELECT u.id, u.username, u.display_name, u.role
             FROM device_tokens dt
             JOIN users u ON u.id = dt.user_id
             WHERE dt.token_hash = ?1 AND dt.approved_at IS NOT NULL
               AND (dt.expires_at IS NULL OR dt.expires_at > ?2)",
            rusqlite::params![token_hash, now],
            |r| {
                Ok(AuthUser {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    role: r.get(3)?,
                })
            },
        )
        .optional()?;

    Ok(device_user)
}

pub fn poll_device_pairing(
    conn: &Connection,
    token_hash: &str,
    now: i64,
) -> Result<Option<(bool, Option<String>)>, AppError> {
    let row = conn
        .query_row(
            "SELECT dt.approved_at, dt.expires_at, u.role
             FROM device_tokens dt
             LEFT JOIN users u ON u.id = dt.user_id
             WHERE dt.token_hash = ?1",
            [token_hash],
            |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?;

    let Some((approved_at, expires_at, role)) = row else {
        return Ok(None);
    };

    if approved_at.is_none() && expires_at.is_some_and(|exp| exp <= now) {
        return Ok(None);
    }

    Ok(Some((approved_at.is_some(), role)))
}

pub fn count_pending_outbox(conn: &Connection) -> Result<i64, AppError> {
    let cnt: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_outbox WHERE acked_at IS NULL",
        [],
        |r| r.get(0),
    )?;
    Ok(cnt)
}

pub fn get_pending_outbox(
    conn: &Connection,
    after_seq: i64,
    limit: usize,
) -> Result<Vec<OutboxItem>, AppError> {
    let capped = limit.clamp(1, 500) as i64;
    let mut stmt = conn.prepare(
        "SELECT seq_id, lrc_uuid, change_type, payload_json, created_at
         FROM sync_outbox
         WHERE acked_at IS NULL AND seq_id > ?1
         ORDER BY seq_id ASC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map([after_seq, capped], |r| {
        let raw_payload: String = r.get(3)?;
        let payload: serde_json::Value =
            serde_json::from_str(&raw_payload).unwrap_or(serde_json::Value::Null);
        Ok(OutboxItem {
            seq_id: r.get(0)?,
            lrc_uuid: r.get(1)?,
            change_type: r.get(2)?,
            payload,
            created_at: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_active_lrc_uuids(conn: &Connection) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT lrc_uuid FROM photos WHERE is_deleted = 0 ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

#[derive(Debug, Clone)]
pub struct WebDavFolderRow {
    pub id: i64,
    pub name: String,
    pub year: i32,
    pub photo_count: i64,
}

#[derive(Debug, Clone)]
pub struct WebDavPhotoRow {
    pub id: i64,
    pub content_rev: i64,
    pub filename: String,
    pub captured_at: i64,
    pub updated_at: i64,
    pub file_size_full: i64,
    pub folder_id: Option<i64>,
    pub rating: i32,
    pub family_fav_count: i64,
}

pub fn list_webdav_years(conn: &Connection) -> Result<Vec<i32>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT COALESCE(f.year, 0) AS yr
         FROM folders f
         WHERE EXISTS (
             SELECT 1 FROM photos p
             WHERE p.folder_id = f.id AND p.is_deleted = 0 AND p.pick_flag != -1
         )
         ORDER BY yr DESC",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, i32>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_webdav_folders_for_year(
    conn: &Connection,
    year: i32,
) -> Result<Vec<WebDavFolderRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.name, COALESCE(f.year, 0) AS yr,
                COUNT(p.id) AS active_count
         FROM folders f
         JOIN photos p ON p.folder_id = f.id
         WHERE COALESCE(f.year, 0) = ?1 AND p.is_deleted = 0 AND p.pick_flag != -1
         GROUP BY f.id
         ORDER BY f.name DESC, f.id ASC",
    )?;
    let rows = stmt.query_map([year], |r| {
        Ok(WebDavFolderRow {
            id: r.get(0)?,
            name: r.get(1)?,
            year: r.get(2)?,
            photo_count: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_webdav_photos_for_folder(
    conn: &Connection,
    folder_id: i64,
) -> Result<Vec<WebDavPhotoRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, content_rev, filename, captured_at, updated_at, file_size_full,
                folder_id, rating, family_fav_count
         FROM photos
         WHERE folder_id = ?1 AND is_deleted = 0 AND pick_flag != -1
         ORDER BY captured_at ASC, id ASC",
    )?;
    let rows = stmt.query_map([folder_id], |r| {
        Ok(WebDavPhotoRow {
            id: r.get(0)?,
            content_rev: r.get(1)?,
            filename: r.get(2)?,
            captured_at: r.get(3)?,
            updated_at: r.get(4)?,
            file_size_full: r.get(5)?,
            folder_id: r.get(6)?,
            rating: r.get(7)?,
            family_fav_count: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_webdav_smart_photos(
    conn: &Connection,
    kind: &str,
    limit: usize,
) -> Result<Vec<WebDavPhotoRow>, AppError> {
    let filter = match kind {
        "favorites" => "family_fav_count > 0",
        "five_stars" => "rating = 5",
        "four_plus" => "rating >= 4",
        _ => "1 = 1",
    };
    let sql = format!(
        "SELECT id, content_rev, filename, captured_at, updated_at, file_size_full,
                folder_id, rating, family_fav_count
         FROM photos
         WHERE is_deleted = 0 AND pick_flag != -1 AND {filter}
         ORDER BY captured_at DESC, id DESC
         LIMIT ?1"
    );
    let capped = limit.clamp(1, 10_000) as i64;
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([capped], |r| {
        Ok(WebDavPhotoRow {
            id: r.get(0)?,
            content_rev: r.get(1)?,
            filename: r.get(2)?,
            captured_at: r.get(3)?,
            updated_at: r.get(4)?,
            file_size_full: r.get(5)?,
            folder_id: r.get(6)?,
            rating: r.get(7)?,
            family_fav_count: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_webdav_photo_by_id(
    conn: &Connection,
    id: i64,
) -> Result<Option<WebDavPhotoRow>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, content_rev, filename, captured_at, updated_at, file_size_full,
                    folder_id, rating, family_fav_count
             FROM photos
             WHERE id = ?1 AND is_deleted = 0 AND pick_flag != -1",
            [id],
            |r| {
                Ok(WebDavPhotoRow {
                    id: r.get(0)?,
                    content_rev: r.get(1)?,
                    filename: r.get(2)?,
                    captured_at: r.get(3)?,
                    updated_at: r.get(4)?,
                    file_size_full: r.get(5)?,
                    folder_id: r.get(6)?,
                    rating: r.get(7)?,
                    family_fav_count: r.get(8)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}
