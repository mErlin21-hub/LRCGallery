use std::collections::HashMap;
use std::path::Path;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::auth::{extract_token_from_headers, sha256_hex, verify_password};
use crate::db::now_ms;
use crate::db::queries::{
    count_users, find_user_with_hash, get_webdav_photo_by_id, list_webdav_folders_for_year,
    list_webdav_photos_for_folder, list_webdav_smart_photos, list_webdav_years,
    resolve_session_or_device, WebDavFolderRow, WebDavPhotoRow,
};
use crate::error::AppError;
use crate::media::{disk_path, MediaTier};
use crate::routes::AppState;

const ALLOW_METHODS: &str = "OPTIONS, PROPFIND, GET, HEAD";

#[derive(Clone)]
struct DavEntry {
    href: String,
    display_name: String,
    is_collection: bool,
    content_length: u64,
    last_modified_ms: i64,
    etag: Option<String>,
}

enum DavTarget {
    Collection {
        self_entry: DavEntry,
        children: Vec<DavEntry>,
    },
    File {
        entry: DavEntry,
        photo: WebDavPhotoRow,
    },
}

fn check_webdav_auth(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let conn = state.read_pool.get()?;
    if count_users(&conn)? == 0 {
        return Ok(());
    }

    if let Some(auth_val) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(b64) = auth_val
            .strip_prefix("Basic ")
            .or_else(|| auth_val.strip_prefix("basic "))
        {
            if let Ok(raw) = BASE64.decode(b64.trim()) {
                if let Ok(creds) = std::str::from_utf8(&raw) {
                    if let Some((user, pass)) = creds.split_once(':') {
                        if let Some((_u, hash)) = find_user_with_hash(&conn, user)? {
                            if verify_password(pass, &hash) {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(token) = extract_token_from_headers(headers) {
        let token_hash = sha256_hex(&token);
        if resolve_session_or_device(&conn, &token_hash, now_ms())?.is_some() {
            return Ok(());
        }
    }

    Err(AppError::Unauthorized("WebDAV authentication required".into()))
}

fn unauthorized_response() -> Response {
    Response::builder()
        .status(StatusCode::UNAUTHORIZED)
        .header(header::WWW_AUTHENTICATE, "Basic realm=\"LRCGallery WebDAV\"")
        .body(Body::from("Unauthorized"))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

fn epoch_ms_to_civil(epoch_ms: i64) -> (i64, u32, u32, u32, u32, u32, usize) {
    let secs = epoch_ms.div_euclid(1000);
    let day_secs = secs.rem_euclid(86_400);
    let hour = (day_secs / 3600) as u32;
    let min = ((day_secs % 3600) / 60) as u32;
    let sec = (day_secs % 60) as u32;

    let days_since_epoch = secs.div_euclid(86_400);
    // 1970-01-01 was Thursday (index 4 where 0=Sun)
    let weekday = (days_since_epoch + 4).rem_euclid(7) as usize;

    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (mp + if mp < 10 { 3 } else { -9 }) as u32;
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d, hour, min, sec, weekday)
}

fn format_http_date(epoch_ms: i64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (y, m, d, hh, mm, ss, wd) = epoch_ms_to_civil(epoch_ms.max(0));
    let m_idx = (m.clamp(1, 12) - 1) as usize;
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        DAYS[wd], d, MONTHS[m_idx], y, hh, mm, ss
    )
}

fn format_iso_date(epoch_ms: i64) -> String {
    let (y, m, d, hh, mm, ss, _) = epoch_ms_to_civil(epoch_ms.max(0));
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

fn sanitize_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == ':' || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_photo_filename(row: &WebDavPhotoRow) -> String {
    let (y, m, d, _, _, _, _) = epoch_ms_to_civil(row.captured_at.max(0));
    let stem = row
        .filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&row.filename);
    let clean_stem: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_stem = clean_stem.trim_matches('_');
    let final_stem = if safe_stem.is_empty() {
        "photo"
    } else {
        safe_stem
    };
    format!("{y:04}-{m:02}-{d:02}_{final_stem}_{}.jpg", row.id)
}

fn parse_photo_id(filename: &str) -> Option<i64> {
    let lower = filename.to_ascii_lowercase();
    if !lower.ends_with(".jpg") && !lower.ends_with(".jpeg") {
        return None;
    }
    let stem = filename.rsplit_once('.')?.0;
    let id_str = stem.rsplit_once('_')?.1;
    id_str.parse::<i64>().ok().filter(|&id| id > 0)
}

fn encode_uri_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for &b in seg.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode_uri_segment(seg: &str) -> String {
    let bytes = seg.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode_href(segments: &[&str], is_collection: bool) -> String {
    let mut href = String::from("/webdav/");
    for seg in segments {
        href.push_str(&encode_uri_segment(seg));
        href.push('/');
    }
    if !is_collection && !segments.is_empty() {
        href.pop();
    }
    href
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn folder_entries_with_unique_names(folders: Vec<WebDavFolderRow>) -> Vec<(String, WebDavFolderRow)> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let sanitized: Vec<(String, WebDavFolderRow)> = folders
        .into_iter()
        .map(|f| {
            let base = sanitize_segment(&f.name);
            *counts.entry(base.clone()).or_insert(0) += 1;
            (base, f)
        })
        .collect();

    sanitized
        .into_iter()
        .map(|(base, f)| {
            if counts.get(&base).copied().unwrap_or(0) > 1 {
                (format!("{base} ({})", f.id), f)
            } else {
                (base, f)
            }
        })
        .collect()
}

fn resolved_file_size(media_root: &Path, photo: &WebDavPhotoRow) -> u64 {
    if photo.file_size_full > 0 {
        return photo.file_size_full as u64;
    }
    let p = disk_path(media_root, MediaTier::Full, photo.id, photo.content_rev);
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn photo_entry(media_root: &Path, prefix: &[&str], p: &WebDavPhotoRow) -> DavEntry {
    let fname = format_photo_filename(p);
    let mut segs = Vec::with_capacity(prefix.len() + 1);
    segs.extend_from_slice(prefix);
    segs.push(&fname);
    DavEntry {
        href: encode_href(&segs, false),
        display_name: fname,
        is_collection: false,
        content_length: resolved_file_size(media_root, p),
        last_modified_ms: p.updated_at.max(p.captured_at),
        etag: Some(format!("\"p{}-r{}\"", p.id, p.content_rev)),
    }
}

fn collection_entry(segments: &[&str], display_name: &str, mtime_ms: i64) -> DavEntry {
    DavEntry {
        href: encode_href(segments, true),
        display_name: display_name.to_string(),
        is_collection: true,
        content_length: 0,
        last_modified_ms: mtime_ms,
        etag: None,
    }
}

fn parse_year_segment(seg: &str) -> Option<i32> {
    if seg == "Other" {
        Some(0)
    } else {
        seg.parse::<i32>().ok().filter(|&y| y > 0)
    }
}

fn format_year_segment(year: i32) -> String {
    if year > 0 {
        year.to_string()
    } else {
        "Other".to_string()
    }
}

fn resolve_dav_target(
    state: &AppState,
    raw_uri_path: &str,
) -> Result<Option<DavTarget>, AppError> {
    if raw_uri_path == "/" {
        let now = now_ms();
        return Ok(Some(DavTarget::Collection {
            self_entry: DavEntry {
                href: "/".to_string(),
                display_name: "LRCGallery".to_string(),
                is_collection: true,
                content_length: 0,
                last_modified_ms: now,
                etag: None,
            },
            children: vec![collection_entry(&[], "webdav", now)],
        }));
    }

    let trimmed = raw_uri_path
        .strip_prefix("/webdav")
        .unwrap_or(raw_uri_path)
        .trim_matches('/');

    let segments: Vec<String> = if trimmed.is_empty() {
        Vec::new()
    } else {
        trimmed
            .split('/')
            .filter(|s| !s.is_empty())
            .map(decode_uri_segment)
            .collect()
    };

    if segments.iter().any(|s| s == "." || s == "..") {
        return Ok(None);
    }

    let conn = state.read_pool.get()?;
    let now = now_ms();

    match segments.as_slice() {
        [] => {
            let children = vec![
                collection_entry(&["Events"], "Events", now),
                collection_entry(&["Favorites"], "Favorites", now),
                collection_entry(&["5 Stars"], "5 Stars", now),
                collection_entry(&["4+ Stars"], "4+ Stars", now),
                collection_entry(&["Recent"], "Recent", now),
            ];
            Ok(Some(DavTarget::Collection {
                self_entry: collection_entry(&[], "LRCGallery", now),
                children,
            }))
        }
        [root] if root == "Events" => {
            let years = list_webdav_years(&conn)?;
            let children = years
                .into_iter()
                .map(|y| {
                    let lbl = format_year_segment(y);
                    collection_entry(&["Events", &lbl], &lbl, now)
                })
                .collect();
            Ok(Some(DavTarget::Collection {
                self_entry: collection_entry(&["Events"], "Events", now),
                children,
            }))
        }
        [root, year_seg] if root == "Events" => {
            let Some(yr) = parse_year_segment(year_seg) else {
                return Ok(None);
            };
            let folders = list_webdav_folders_for_year(&conn, yr)?;
            let children = folder_entries_with_unique_names(folders)
                .into_iter()
                .map(|(name, _f)| collection_entry(&["Events", year_seg, &name], &name, now))
                .collect();
            Ok(Some(DavTarget::Collection {
                self_entry: collection_entry(&["Events", year_seg], year_seg, now),
                children,
            }))
        }
        [root, year_seg, folder_seg] if root == "Events" => {
            let Some(yr) = parse_year_segment(year_seg) else {
                return Ok(None);
            };
            let folders = folder_entries_with_unique_names(list_webdav_folders_for_year(&conn, yr)?);
            let Some((_, folder)) = folders.into_iter().find(|(name, _)| name == folder_seg) else {
                return Ok(None);
            };
            let photos = list_webdav_photos_for_folder(&conn, folder.id)?;
            let prefix = ["Events", year_seg.as_str(), folder_seg.as_str()];
            let children = photos
                .iter()
                .map(|p| photo_entry(&state.media_root, &prefix, p))
                .collect();
            Ok(Some(DavTarget::Collection {
                self_entry: collection_entry(&prefix, folder_seg, now),
                children,
            }))
        }
        [root, year_seg, folder_seg, file_seg] if root == "Events" => {
            let Some(yr) = parse_year_segment(year_seg) else {
                return Ok(None);
            };
            let Some(photo_id) = parse_photo_id(file_seg) else {
                return Ok(None);
            };
            let folders = folder_entries_with_unique_names(list_webdav_folders_for_year(&conn, yr)?);
            let Some((_, folder)) = folders.into_iter().find(|(name, _)| name == folder_seg) else {
                return Ok(None);
            };
            let Some(photo) = get_webdav_photo_by_id(&conn, photo_id)? else {
                return Ok(None);
            };
            if photo.folder_id != Some(folder.id) {
                return Ok(None);
            }
            let prefix = ["Events", year_seg.as_str(), folder_seg.as_str()];
            let entry = photo_entry(&state.media_root, &prefix, &photo);
            Ok(Some(DavTarget::File { entry, photo }))
        }
        [smart] if matches!(smart.as_str(), "Favorites" | "5 Stars" | "4+ Stars" | "Recent") => {
            let (kind, limit) = match smart.as_str() {
                "Favorites" => ("favorites", 5000),
                "5 Stars" => ("five_stars", 5000),
                "4+ Stars" => ("four_plus", 5000),
                _ => ("recent", 500),
            };
            let photos = list_webdav_smart_photos(&conn, kind, limit)?;
            let prefix = [smart.as_str()];
            let children = photos
                .iter()
                .map(|p| photo_entry(&state.media_root, &prefix, p))
                .collect();
            Ok(Some(DavTarget::Collection {
                self_entry: collection_entry(&prefix, smart, now),
                children,
            }))
        }
        [smart, file_seg]
            if matches!(smart.as_str(), "Favorites" | "5 Stars" | "4+ Stars" | "Recent") =>
        {
            let Some(photo_id) = parse_photo_id(file_seg) else {
                return Ok(None);
            };
            let Some(photo) = get_webdav_photo_by_id(&conn, photo_id)? else {
                return Ok(None);
            };
            let allowed = match smart.as_str() {
                "Favorites" => photo.family_fav_count > 0,
                "5 Stars" => photo.rating == 5,
                "4+ Stars" => photo.rating >= 4,
                _ => true,
            };
            if !allowed {
                return Ok(None);
            }
            let prefix = [smart.as_str()];
            let entry = photo_entry(&state.media_root, &prefix, &photo);
            Ok(Some(DavTarget::File { entry, photo }))
        }
        _ => Ok(None),
    }
}

fn append_propfind_response(xml: &mut String, entry: &DavEntry) {
    let last_mod = format_http_date(entry.last_modified_ms);
    let iso_date = format_iso_date(entry.last_modified_ms);
    xml.push_str("<d:response>");
    xml.push_str("<d:href>");
    xml.push_str(&xml_escape(&entry.href));
    xml.push_str("</d:href>");
    xml.push_str("<d:propstat><d:prop>");
    xml.push_str("<d:displayname>");
    xml.push_str(&xml_escape(&entry.display_name));
    xml.push_str("</d:displayname>");
    xml.push_str("<d:getlastmodified>");
    xml.push_str(&xml_escape(&last_mod));
    xml.push_str("</d:getlastmodified>");
    xml.push_str("<d:creationdate>");
    xml.push_str(&xml_escape(&iso_date));
    xml.push_str("</d:creationdate>");
    if entry.is_collection {
        xml.push_str("<d:resourcetype><d:collection/></d:resourcetype>");
    } else {
        xml.push_str("<d:resourcetype/>");
        xml.push_str(&format!(
            "<d:getcontentlength>{}</d:getcontentlength>",
            entry.content_length
        ));
        xml.push_str("<d:getcontenttype>image/jpeg</d:getcontenttype>");
        if let Some(ref etag) = entry.etag {
            xml.push_str("<d:getetag>");
            xml.push_str(&xml_escape(etag));
            xml.push_str("</d:getetag>");
        }
    }
    xml.push_str("</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>");
    xml.push_str("</d:response>");
}

fn build_propfind_xml(target: &DavTarget, depth_zero: bool) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><d:multistatus xmlns:d=\"DAV:\">",
    );
    match target {
        DavTarget::Collection {
            self_entry,
            children,
        } => {
            append_propfind_response(&mut xml, self_entry);
            if !depth_zero {
                for child in children {
                    append_propfind_response(&mut xml, child);
                }
            }
        }
        DavTarget::File { entry, .. } => {
            append_propfind_response(&mut xml, entry);
        }
    }
    xml.push_str("</d:multistatus>");
    xml
}

fn build_html_index(self_entry: &DavEntry, children: &[DavEntry]) -> String {
    let mut html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{} — LRCGallery WebDAV</title><style>body{{margin:0;padding:24px;background:#0a0a0c;color:#f4f4f5;font:14px/1.5 -apple-system,BlinkMacSystemFont,sans-serif}}h1{{font-size:18px;margin:0 0 16px;color:#fbbf24}}ul{{list-style:none;padding:0;margin:0;display:grid;gap:6px;max-width:760px}}a{{display:flex;justify-content:space-between;padding:8px 12px;border-radius:8px;background:#141419;border:1px solid #27272a;color:#e4e4e7;text-decoration:none}}a:hover{{border-color:#f59e0b}}</style></head><body><h1>{}</h1><ul>",
        xml_escape(&self_entry.display_name),
        xml_escape(&self_entry.display_name)
    );
    if self_entry.href != "/webdav/" {
        html.push_str("<li><a href=\"../\"><span>..</span><span>Parent</span></a></li>");
    }
    for c in children {
        let meta = if c.is_collection {
            "Folder".to_string()
        } else {
            format!("{:.1} MB", (c.content_length as f64) / (1024.0 * 1024.0))
        };
        html.push_str(&format!(
            "<li><a href=\"{}\"><span>{}</span><span>{}</span></a></li>",
            xml_escape(&c.href),
            xml_escape(&c.display_name),
            xml_escape(&meta)
        ));
    }
    html.push_str("</ul></body></html>");
    html
}

fn parse_single_byte_range(range_hdr: &str, total_len: u64) -> Option<(u64, u64)> {
    if total_len == 0 {
        return None;
    }
    let spec = range_hdr.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start: u64 = start_s.trim().parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total_len - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total_len - 1)
    };
    if start > end {
        None
    } else {
        Some((start, end))
    }
}

pub async fn handle_webdav(State(state): State<AppState>, req: Request) -> Result<Response, AppError> {
    let method = req.method().as_str().to_string();
    let uri_path = req.uri().path().to_string();

    if method == "OPTIONS" {
        return Response::builder()
            .status(StatusCode::OK)
            .header("DAV", "1")
            .header(header::ALLOW, ALLOW_METHODS)
            .header("MS-Author-Via", "DAV")
            .header(header::CONTENT_LENGTH, "0")
            .body(Body::empty())
            .map_err(|e| AppError::Internal(format!("OPTIONS response failed: {e}")));
    }

    if !matches!(method.as_str(), "PROPFIND" | "GET" | "HEAD") {
        return Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .header(header::ALLOW, ALLOW_METHODS)
            .body(Body::from("Read-only WebDAV endpoint"))
            .map_err(|e| AppError::Internal(format!("405 response failed: {e}")));
    }

    let headers = req.headers().clone();
    let auth_state = state.clone();
    let auth_headers = headers.clone();
    let auth_res = tokio::task::spawn_blocking(move || check_webdav_auth(&auth_state, &auth_headers))
        .await
        .map_err(|e| AppError::Internal(format!("auth task failed: {e}")))?;
    if let Err(AppError::Unauthorized(_)) = auth_res {
        return Ok(unauthorized_response());
    }
    auth_res?;

    let target_state = state.clone();
    let path_for_lookup = uri_path.clone();
    let target = tokio::task::spawn_blocking(move || resolve_dav_target(&target_state, &path_for_lookup))
        .await
        .map_err(|e| AppError::Internal(format!("webdav resolve task failed: {e}")))??;

    let Some(target) = target else {
        return Ok(Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("Not found"))
            .unwrap_or_else(|_| Response::new(Body::empty())));
    };

    if method == "PROPFIND" {
        let depth_zero = headers
            .get("Depth")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim() == "0")
            .unwrap_or(false);
        let xml = build_propfind_xml(&target, depth_zero);
        return Response::builder()
            .status(StatusCode::MULTI_STATUS)
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .header("DAV", "1")
            .body(Body::from(xml))
            .map_err(|e| AppError::Internal(format!("PROPFIND response failed: {e}")));
    }

    match target {
        DavTarget::Collection {
            self_entry,
            children,
        } => {
            if method == "HEAD" {
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(Body::empty())
                    .map_err(|e| AppError::Internal(format!("HEAD response failed: {e}")))
            } else {
                let html = build_html_index(&self_entry, &children);
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(Body::from(html))
                    .map_err(|e| AppError::Internal(format!("GET index response failed: {e}")))
            }
        }
        DavTarget::File { entry, photo } => {
            let disk = disk_path(&state.media_root, MediaTier::Full, photo.id, photo.content_rev);
            let meta = tokio::fs::metadata(&disk)
                .await
                .map_err(|_| AppError::NotFound("media file missing on disk".into()))?;
            let total_len = meta.len();
            let last_mod = format_http_date(entry.last_modified_ms);
            let etag = entry
                .etag
                .clone()
                .unwrap_or_else(|| format!("\"p{}-r{}\"", photo.id, photo.content_rev));

            if let Some(range_raw) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
                if let Some((start, end)) = parse_single_byte_range(range_raw, total_len) {
                    let chunk_len = end - start + 1;
                    let mut builder = Response::builder()
                        .status(StatusCode::PARTIAL_CONTENT)
                        .header(header::CONTENT_TYPE, "image/jpeg")
                        .header(header::ACCEPT_RANGES, "bytes")
                        .header(header::CONTENT_LENGTH, chunk_len.to_string())
                        .header(
                            header::CONTENT_RANGE,
                            format!("bytes {start}-{end}/{total_len}"),
                        )
                        .header(header::ETAG, etag)
                        .header(header::LAST_MODIFIED, last_mod)
                        .header(header::CACHE_CONTROL, "private, max-age=3600");

                    if method == "HEAD" {
                        return builder
                            .body(Body::empty())
                            .map_err(|e| AppError::Internal(format!("HEAD range failed: {e}")));
                    }

                    let mut file = tokio::fs::File::open(&disk)
                        .await
                        .map_err(|_| AppError::NotFound("media file missing on disk".into()))?;
                    file.seek(std::io::SeekFrom::Start(start))
                        .await
                        .map_err(|e| AppError::Internal(format!("file seek failed: {e}")))?;
                    let stream = ReaderStream::new(file.take(chunk_len));
                    if let Some(hdrs) = builder.headers_mut() {
                        if let Ok(v) = HeaderValue::from_str(&format!(
                            "inline; filename=\"{}\"",
                            entry.display_name
                        )) {
                            hdrs.insert(header::CONTENT_DISPOSITION, v);
                        }
                    }
                    return builder
                        .body(Body::from_stream(stream))
                        .map_err(|e| AppError::Internal(format!("range stream failed: {e}")));
                }
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                    .body(Body::empty())
                    .map_err(|e| AppError::Internal(format!("416 response failed: {e}")));
            }

            let mut builder = Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "image/jpeg")
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CONTENT_LENGTH, total_len.to_string())
                .header(header::ETAG, etag)
                .header(header::LAST_MODIFIED, last_mod)
                .header(header::CACHE_CONTROL, "private, max-age=3600");
            if let Some(hdrs) = builder.headers_mut() {
                if let Ok(v) = HeaderValue::from_str(&format!(
                    "inline; filename=\"{}\"",
                    entry.display_name
                )) {
                    hdrs.insert(header::CONTENT_DISPOSITION, v);
                }
            }

            if method == "HEAD" {
                builder
                    .body(Body::empty())
                    .map_err(|e| AppError::Internal(format!("HEAD response failed: {e}")))
            } else {
                let file = tokio::fs::File::open(&disk)
                    .await
                    .map_err(|_| AppError::NotFound("media file missing on disk".into()))?;
                let stream = ReaderStream::new(file);
                builder
                    .body(Body::from_stream(stream))
                    .map_err(|e| AppError::Internal(format!("file stream failed: {e}")))
            }
        }
    }
}
