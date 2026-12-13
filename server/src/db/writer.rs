use std::collections::HashSet;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use tokio::sync::{mpsc, oneshot};

use crate::db::{apply_pragmas, epoch_ms_to_year_ym, now_ms, parse_shutter_sec};
use crate::error::AppError;
use crate::models::{
    AuthUser, BatchMetadataResponse, CurationUpdateRequest, CurationUpdateResponse, IngestMetadata,
};

#[derive(Debug, Clone)]
pub struct UpsertMediaInput {
    pub meta: IngestMetadata,
    pub width: i32,
    pub height: i32,
    pub aspect_ratio: f64,
    pub thumbhash: String,
    pub dominant_hex: String,
    pub full_long_edge: i32,
    pub file_size_full: i64,
}

#[derive(Debug, Clone)]
pub struct UpsertMediaResult {
    pub photo_id: i64,
    pub content_rev: i64,
    pub old_content_rev: Option<i64>,
    pub meta_rev: i64,
}

#[derive(Debug, Clone)]
pub struct DeletedMediaRef {
    pub photo_id: i64,
    pub content_rev: i64,
}

enum WriteCmd {
    UpsertWithMedia {
        input: UpsertMediaInput,
        reply: oneshot::Sender<Result<UpsertMediaResult, AppError>>,
    },
    BatchUpsertMetadata {
        items: Vec<IngestMetadata>,
        reply: oneshot::Sender<Result<BatchMetadataResponse, AppError>>,
    },
    SoftDelete {
        lrc_uuids: Vec<String>,
        reply: oneshot::Sender<Result<Vec<DeletedMediaRef>, AppError>>,
    },
    UpdateCuration {
        photo_id: i64,
        req: CurationUpdateRequest,
        actor_user_id: Option<i64>,
        is_owner: bool,
        reply: oneshot::Sender<Result<CurationUpdateResponse, AppError>>,
    },
    SetSetting {
        key: String,
        value: String,
        reply: oneshot::Sender<Result<(), AppError>>,
    },
    AckOutbox {
        seq_ids: Vec<i64>,
        reply: oneshot::Sender<Result<usize, AppError>>,
    },
    ClearOutbox {
        reply: oneshot::Sender<Result<usize, AppError>>,
    },
    CreateUser {
        username: String,
        display_name: String,
        role: String,
        password_hash: String,
        only_if_empty: bool,
        reply: oneshot::Sender<Result<AuthUser, AppError>>,
    },
    DeleteUser {
        user_id: i64,
        reply: oneshot::Sender<Result<bool, AppError>>,
    },
    CreateSession {
        user_id: i64,
        token_hash: String,
        expires_at: i64,
        reply: oneshot::Sender<Result<(), AppError>>,
    },
    DeleteSession {
        token_hash: String,
        reply: oneshot::Sender<Result<(), AppError>>,
    },
    CreateDevicePairing {
        device_name: String,
        token_hash: String,
        pairing_code: String,
        expires_at: i64,
        reply: oneshot::Sender<Result<(), AppError>>,
    },
    ApproveDevicePairing {
        user_code: String,
        owner_id: i64,
        reply: oneshot::Sender<Result<bool, AppError>>,
    },
}

/// Single serialized SQLite writer actor to prevent SQLITE_BUSY under concurrent requests.
#[derive(Clone)]
pub struct DbWriter {
    tx: mpsc::Sender<WriteCmd>,
}

impl DbWriter {
    pub fn spawn(db_path: &Path) -> Result<Self, AppError> {
        let mut conn = Connection::open(db_path)?;
        apply_pragmas(&conn)?;

        let (tx, mut rx) = mpsc::channel::<WriteCmd>(256);
        std::thread::Builder::new()
            .name("sqlite-writer".to_string())
            .spawn(move || {
                while let Some(cmd) = rx.blocking_recv() {
                    match cmd {
                        WriteCmd::UpsertWithMedia { input, reply } => {
                            let _ = reply.send(exec_upsert_with_media(&mut conn, input));
                        }
                        WriteCmd::BatchUpsertMetadata { items, reply } => {
                            let _ = reply.send(exec_batch_metadata(&mut conn, items));
                        }
                        WriteCmd::SoftDelete { lrc_uuids, reply } => {
                            let _ = reply.send(exec_soft_delete(&mut conn, lrc_uuids));
                        }
                        WriteCmd::UpdateCuration {
                            photo_id,
                            req,
                            actor_user_id,
                            is_owner,
                            reply,
                        } => {
                            let _ = reply.send(exec_update_curation(
                                &mut conn,
                                photo_id,
                                req,
                                actor_user_id,
                                is_owner,
                            ));
                        }
                        WriteCmd::SetSetting { key, value, reply } => {
                            let _ = reply.send(exec_set_setting(&mut conn, &key, &value));
                        }
                        WriteCmd::AckOutbox { seq_ids, reply } => {
                            let _ = reply.send(exec_ack_outbox(&mut conn, seq_ids));
                        }
                        WriteCmd::ClearOutbox { reply } => {
                            let _ = reply.send(exec_clear_outbox(&mut conn));
                        }
                        WriteCmd::CreateUser {
                            username,
                            display_name,
                            role,
                            password_hash,
                            only_if_empty,
                            reply,
                        } => {
                            let _ = reply.send(exec_create_user(
                                &mut conn,
                                &username,
                                &display_name,
                                &role,
                                &password_hash,
                                only_if_empty,
                            ));
                        }
                        WriteCmd::DeleteUser { user_id, reply } => {
                            let _ = reply.send(exec_delete_user(&mut conn, user_id));
                        }
                        WriteCmd::CreateSession {
                            user_id,
                            token_hash,
                            expires_at,
                            reply,
                        } => {
                            let _ = reply.send(exec_create_session(
                                &mut conn,
                                user_id,
                                &token_hash,
                                expires_at,
                            ));
                        }
                        WriteCmd::DeleteSession { token_hash, reply } => {
                            let _ = reply.send(exec_delete_session(&mut conn, &token_hash));
                        }
                        WriteCmd::CreateDevicePairing {
                            device_name,
                            token_hash,
                            pairing_code,
                            expires_at,
                            reply,
                        } => {
                            let _ = reply.send(exec_create_device_pairing(
                                &mut conn,
                                &device_name,
                                &token_hash,
                                &pairing_code,
                                expires_at,
                            ));
                        }
                        WriteCmd::ApproveDevicePairing {
                            user_code,
                            owner_id,
                            reply,
                        } => {
                            let _ = reply.send(exec_approve_device_pairing(
                                &mut conn,
                                &user_code,
                                owner_id,
                            ));
                        }
                    }
                }
            })
            .map_err(|e| AppError::Internal(format!("failed to spawn sqlite writer thread: {e}")))?;

        Ok(Self { tx })
    }

    pub async fn upsert_with_media(
        &self,
        input: UpsertMediaInput,
    ) -> Result<UpsertMediaResult, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::UpsertWithMedia { input, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn batch_upsert_metadata(
        &self,
        items: Vec<IngestMetadata>,
    ) -> Result<BatchMetadataResponse, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::BatchUpsertMetadata { items, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn soft_delete(
        &self,
        lrc_uuids: Vec<String>,
    ) -> Result<Vec<DeletedMediaRef>, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::SoftDelete { lrc_uuids, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn update_curation(
        &self,
        photo_id: i64,
        req: CurationUpdateRequest,
    ) -> Result<CurationUpdateResponse, AppError> {
        self.update_curation_for_actor(photo_id, req, None, true)
            .await
    }

    pub async fn update_curation_for_actor(
        &self,
        photo_id: i64,
        req: CurationUpdateRequest,
        actor_user_id: Option<i64>,
        is_owner: bool,
    ) -> Result<CurationUpdateResponse, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::UpdateCuration {
                photo_id,
                req,
                actor_user_id,
                is_owner,
                reply,
            })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn set_setting(&self, key: String, value: String) -> Result<(), AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::SetSetting { key, value, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn ack_outbox(&self, seq_ids: Vec<i64>) -> Result<usize, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::AckOutbox { seq_ids, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn clear_pending_outbox(&self) -> Result<usize, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::ClearOutbox { reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn create_user(
        &self,
        username: String,
        display_name: String,
        role: String,
        password_hash: String,
        only_if_empty: bool,
    ) -> Result<AuthUser, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::CreateUser {
                username,
                display_name,
                role,
                password_hash,
                only_if_empty,
                reply,
            })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn delete_user(&self, user_id: i64) -> Result<bool, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::DeleteUser { user_id, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn create_session(
        &self,
        user_id: i64,
        token_hash: String,
        expires_at: i64,
    ) -> Result<(), AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::CreateSession {
                user_id,
                token_hash,
                expires_at,
                reply,
            })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn delete_session(&self, token_hash: String) -> Result<(), AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::DeleteSession { token_hash, reply })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn create_device_pairing(
        &self,
        device_name: String,
        token_hash: String,
        pairing_code: String,
        expires_at: i64,
    ) -> Result<(), AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::CreateDevicePairing {
                device_name,
                token_hash,
                pairing_code,
                expires_at,
                reply,
            })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }

    pub async fn approve_device_pairing(
        &self,
        user_code: String,
        owner_id: i64,
    ) -> Result<bool, AppError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(WriteCmd::ApproveDevicePairing {
                user_code,
                owner_id,
                reply,
            })
            .await
            .map_err(|_| AppError::Internal("sqlite writer closed".into()))?;
        rx.await
            .map_err(|_| AppError::Internal("sqlite writer dropped reply".into()))?
    }
}

fn ensure_camera(tx: &Transaction<'_>, make: Option<&str>, model: Option<&str>) -> Result<Option<i64>, rusqlite::Error> {
    let (mk, md) = match (make.map(str::trim).filter(|s| !s.is_empty()), model.map(str::trim).filter(|s| !s.is_empty())) {
        (Some(a), Some(b)) => (a, b),
        (None, Some(b)) => ("", b),
        (Some(a), None) => (a, ""),
        (None, None) => return Ok(None),
    };
    tx.execute(
        "INSERT OR IGNORE INTO cameras (make, model) VALUES (?1, ?2)",
        params![mk, md],
    )?;
    let id: i64 = tx.query_row(
        "SELECT id FROM cameras WHERE make = ?1 AND model = ?2",
        params![mk, md],
        |r| r.get(0),
    )?;
    Ok(Some(id))
}

fn ensure_lens(tx: &Transaction<'_>, lens: Option<&str>) -> Result<Option<i64>, rusqlite::Error> {
    let Some(name) = lens.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    tx.execute("INSERT OR IGNORE INTO lenses (name) VALUES (?1)", params![name])?;
    let id: i64 = tx.query_row("SELECT id FROM lenses WHERE name = ?1", params![name], |r| r.get(0))?;
    Ok(Some(id))
}

fn ensure_folder(
    tx: &Transaction<'_>,
    path: Option<&str>,
    name: Option<&str>,
    year: i32,
) -> Result<Option<(i64, String)>, rusqlite::Error> {
    let Some(clean_path) = path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let display_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            clean_path
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(clean_path)
                .to_string()
        });
    tx.execute(
        "INSERT INTO folders (path, name, year) VALUES (?1, ?2, ?3)
         ON CONFLICT(path) DO UPDATE SET name = excluded.name, year = COALESCE(excluded.year, folders.year)",
        params![clean_path, display_name, year],
    )?;
    let id: i64 = tx.query_row("SELECT id FROM folders WHERE path = ?1", params![clean_path], |r| r.get(0))?;
    Ok(Some((id, display_name)))
}

fn sync_collections_and_keywords(
    tx: &Transaction<'_>,
    photo_id: i64,
    meta: &IngestMetadata,
) -> Result<String, rusqlite::Error> {
    tx.execute("DELETE FROM photo_collections WHERE photo_id = ?1", params![photo_id])?;
    for col in &meta.collections {
        if col.lrc_id.trim().is_empty() {
            continue;
        }
        tx.execute(
            "INSERT INTO collections (lrc_id, name, is_smart) VALUES (?1, ?2, ?3)
             ON CONFLICT(lrc_id) DO UPDATE SET name = excluded.name, is_smart = excluded.is_smart",
            params![col.lrc_id, col.name, col.is_smart as i32],
        )?;
        let cid: i64 = tx.query_row(
            "SELECT id FROM collections WHERE lrc_id = ?1",
            params![col.lrc_id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO photo_collections (photo_id, collection_id) VALUES (?1, ?2)",
            params![photo_id, cid],
        )?;
    }

    tx.execute("DELETE FROM photo_keywords WHERE photo_id = ?1", params![photo_id])?;
    let mut kw_names = Vec::with_capacity(meta.keywords.len());
    for raw_kw in &meta.keywords {
        let full_path = raw_kw.trim();
        if full_path.is_empty() {
            continue;
        }
        let leaf = full_path.rsplit('|').next().unwrap_or(full_path).trim();
        tx.execute(
            "INSERT INTO keywords (name, full_path) VALUES (?1, ?2)
             ON CONFLICT(full_path) DO UPDATE SET name = excluded.name",
            params![leaf, full_path],
        )?;
        let kid: i64 = tx.query_row(
            "SELECT id FROM keywords WHERE full_path = ?1",
            params![full_path],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO photo_keywords (photo_id, keyword_id) VALUES (?1, ?2)",
            params![photo_id, kid],
        )?;
        kw_names.push(full_path.replace('|', " "));
    }
    Ok(kw_names.join(" "))
}

fn upsert_fts_row(
    tx: &Transaction<'_>,
    photo_id: i64,
    meta: &IngestMetadata,
    folder_name: &str,
    keywords_text: &str,
) -> Result<(), rusqlite::Error> {
    tx.execute("DELETE FROM photos_fts WHERE rowid = ?1", params![photo_id])?;
    let location_text = [
        meta.location_city.as_deref().unwrap_or(""),
        meta.location_country.as_deref().unwrap_or(""),
    ]
    .join(" ");
    tx.execute(
        "INSERT INTO photos_fts (rowid, title, caption, filename, folder_name, keywords_text, location_text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            photo_id,
            meta.title.as_deref().unwrap_or(""),
            meta.caption.as_deref().unwrap_or(""),
            meta.filename,
            folder_name,
            keywords_text,
            location_text.trim(),
        ],
    )?;
    Ok(())
}

fn refresh_folder_stats(tx: &Transaction<'_>, folder_ids: &HashSet<i64>) -> Result<(), rusqlite::Error> {
    for &fid in folder_ids {
        tx.execute(
            "UPDATE folders SET
                photo_count = (SELECT COUNT(*) FROM photos WHERE folder_id = ?1 AND is_deleted = 0),
                cover_id = (SELECT id FROM photos WHERE folder_id = ?1 AND is_deleted = 0 ORDER BY rating DESC, captured_at DESC LIMIT 1)
             WHERE id = ?1",
            params![fid],
        )?;
    }
    Ok(())
}

fn exec_upsert_with_media(
    conn: &mut Connection,
    input: UpsertMediaInput,
) -> Result<UpsertMediaResult, AppError> {
    let tx = conn.transaction()?;
    let now = now_ms();
    let meta = &input.meta;
    let (year, ym) = epoch_ms_to_year_ym(meta.captured_at);
    let rating = meta.rating.clamp(0, 5);
    let pick_flag = meta.pick_flag.clamp(-1, 1);
    let shutter_sec = parse_shutter_sec(meta.shutter_speed.as_deref());

    let camera_id = ensure_camera(&tx, meta.camera_make.as_deref(), meta.camera_model.as_deref())?;
    let lens_id = ensure_lens(&tx, meta.lens.as_deref())?;
    let folder = ensure_folder(&tx, meta.folder_path.as_deref(), meta.folder_name.as_deref(), year)?;
    let (folder_id, folder_display) = match folder {
        Some((id, name)) => (Some(id), name),
        None => (None, String::new()),
    };

    let existing: Option<(i64, i64, i64, Option<i64>, i32)> = tx
        .query_row(
            "SELECT id, content_rev, meta_rev, folder_id, is_deleted FROM photos WHERE lrc_uuid = ?1",
            params![meta.lrc_uuid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;

    let mut touched_folders = HashSet::new();
    if let Some(fid) = folder_id {
        touched_folders.insert(fid);
    }

    let (photo_id, content_rev, old_content_rev, meta_rev) = match existing {
        Some((id, cur_crev, cur_mrev, prev_fid, _was_deleted)) => {
            if let Some(pfid) = prev_fid {
                touched_folders.insert(pfid);
            }
            let new_crev = cur_crev + 1;
            let new_mrev = cur_mrev + 1;
            tx.execute(
                "UPDATE photos SET
                    content_rev = ?1, meta_rev = ?2, develop_hash = ?3, meta_hash = ?4, is_deleted = 0,
                    captured_at = ?5, captured_year = ?6, captured_ym = ?7,
                    width = ?8, height = ?9, aspect_ratio = ?10, thumbhash = ?11, dominant_hex = ?12,
                    rating = ?13, rating_updated_at = ?14, pick_flag = ?15, color_label = ?16,
                    folder_id = ?17, camera_id = ?18, lens_id = ?19,
                    focal_length_mm = ?20, aperture = ?21, shutter_speed = ?22, shutter_sec = ?23, iso = ?24,
                    gps_lat = ?25, gps_lon = ?26, location_city = ?27, location_country = ?28,
                    filename = ?29, title = ?30, caption = ?31,
                    full_long_edge = ?32, file_size_full = ?33, updated_at = ?34
                 WHERE id = ?35",
                params![
                    new_crev, new_mrev, meta.develop_hash, meta.meta_hash,
                    meta.captured_at, year, ym,
                    input.width, input.height, input.aspect_ratio, input.thumbhash, input.dominant_hex,
                    rating, now, pick_flag, meta.color_label,
                    folder_id, camera_id, lens_id,
                    meta.focal_length_mm, meta.aperture, meta.shutter_speed, shutter_sec, meta.iso,
                    meta.gps_lat, meta.gps_lon, meta.location_city, meta.location_country,
                    meta.filename, meta.title, meta.caption,
                    input.full_long_edge, input.file_size_full, now, id,
                ],
            )?;
            (id, new_crev, Some(cur_crev), new_mrev)
        }
        None => {
            tx.execute(
                "INSERT INTO photos (
                    lrc_uuid, content_rev, meta_rev, develop_hash, meta_hash, is_deleted,
                    captured_at, captured_year, captured_ym,
                    width, height, aspect_ratio, thumbhash, dominant_hex,
                    rating, rating_updated_at, pick_flag, color_label,
                    folder_id, camera_id, lens_id,
                    focal_length_mm, aperture, shutter_speed, shutter_sec, iso,
                    gps_lat, gps_lon, location_city, location_country,
                    filename, title, caption, full_long_edge, file_size_full, created_at, updated_at
                ) VALUES (
                    ?1, 1, 1, ?2, ?3, 0,
                    ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18,
                    ?19, ?20, ?21, ?22, ?23,
                    ?24, ?25, ?26, ?27,
                    ?28, ?29, ?30, ?31, ?32, ?33, ?33
                )",
                params![
                    meta.lrc_uuid, meta.develop_hash, meta.meta_hash,
                    meta.captured_at, year, ym,
                    input.width, input.height, input.aspect_ratio, input.thumbhash, input.dominant_hex,
                    rating, now, pick_flag, meta.color_label,
                    folder_id, camera_id, lens_id,
                    meta.focal_length_mm, meta.aperture, meta.shutter_speed, shutter_sec, meta.iso,
                    meta.gps_lat, meta.gps_lon, meta.location_city, meta.location_country,
                    meta.filename, meta.title, meta.caption,
                    input.full_long_edge, input.file_size_full, now,
                ],
            )?;
            (tx.last_insert_rowid(), 1, None, 1)
        }
    };

    let kw_text = sync_collections_and_keywords(&tx, photo_id, meta)?;
    upsert_fts_row(&tx, photo_id, meta, &folder_display, &kw_text)?;
    refresh_folder_stats(&tx, &touched_folders)?;

    tx.commit()?;
    Ok(UpsertMediaResult {
        photo_id,
        content_rev,
        old_content_rev,
        meta_rev,
    })
}

fn exec_batch_metadata(
    conn: &mut Connection,
    items: Vec<IngestMetadata>,
) -> Result<BatchMetadataResponse, AppError> {
    let tx = conn.transaction()?;
    let now = now_ms();
    let mut updated = 0usize;
    let mut missing = Vec::new();
    let mut touched_folders = HashSet::new();

    for meta in items {
        let existing: Option<(i64, i64, Option<i64>)> = tx
            .query_row(
                "SELECT id, meta_rev, folder_id FROM photos WHERE lrc_uuid = ?1 AND is_deleted = 0",
                params![meta.lrc_uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        let Some((photo_id, cur_mrev, prev_fid)) = existing else {
            missing.push(meta.lrc_uuid);
            continue;
        };
        if let Some(pfid) = prev_fid {
            touched_folders.insert(pfid);
        }

        let (year, ym) = epoch_ms_to_year_ym(meta.captured_at);
        let rating = meta.rating.clamp(0, 5);
        let pick_flag = meta.pick_flag.clamp(-1, 1);
        let shutter_sec = parse_shutter_sec(meta.shutter_speed.as_deref());

        let camera_id = ensure_camera(&tx, meta.camera_make.as_deref(), meta.camera_model.as_deref())?;
        let lens_id = ensure_lens(&tx, meta.lens.as_deref())?;
        let folder = ensure_folder(&tx, meta.folder_path.as_deref(), meta.folder_name.as_deref(), year)?;
        let (folder_id, folder_display) = match folder {
            Some((id, name)) => {
                touched_folders.insert(id);
                (Some(id), name)
            }
            None => (None, String::new()),
        };

        tx.execute(
            "UPDATE photos SET
                meta_rev = ?1, meta_hash = ?2,
                captured_at = ?3, captured_year = ?4, captured_ym = ?5,
                rating = ?6, rating_updated_at = ?7, pick_flag = ?8, color_label = ?9,
                folder_id = ?10, camera_id = ?11, lens_id = ?12,
                focal_length_mm = ?13, aperture = ?14, shutter_speed = ?15, shutter_sec = ?16, iso = ?17,
                gps_lat = ?18, gps_lon = ?19, location_city = ?20, location_country = ?21,
                filename = ?22, title = ?23, caption = ?24, updated_at = ?25
             WHERE id = ?26",
            params![
                cur_mrev + 1, meta.meta_hash,
                meta.captured_at, year, ym,
                rating, now, pick_flag, meta.color_label,
                folder_id, camera_id, lens_id,
                meta.focal_length_mm, meta.aperture, meta.shutter_speed, shutter_sec, meta.iso,
                meta.gps_lat, meta.gps_lon, meta.location_city, meta.location_country,
                meta.filename, meta.title, meta.caption, now, photo_id,
            ],
        )?;

        let kw_text = sync_collections_and_keywords(&tx, photo_id, &meta)?;
        upsert_fts_row(&tx, photo_id, &meta, &folder_display, &kw_text)?;
        updated += 1;
    }

    refresh_folder_stats(&tx, &touched_folders)?;
    tx.commit()?;
    Ok(BatchMetadataResponse { updated, missing })
}

fn exec_soft_delete(
    conn: &mut Connection,
    lrc_uuids: Vec<String>,
) -> Result<Vec<DeletedMediaRef>, AppError> {
    let tx = conn.transaction()?;
    let now = now_ms();
    let mut deleted_refs = Vec::new();
    let mut touched_folders = HashSet::new();

    for uuid in lrc_uuids {
        let existing: Option<(i64, i64, Option<i64>)> = tx
            .query_row(
                "SELECT id, content_rev, folder_id FROM photos WHERE lrc_uuid = ?1 AND is_deleted = 0",
                params![uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        if let Some((photo_id, content_rev, folder_id)) = existing {
            if let Some(fid) = folder_id {
                touched_folders.insert(fid);
            }
            tx.execute(
                "UPDATE photos SET is_deleted = 1, updated_at = ?1 WHERE id = ?2",
                params![now, photo_id],
            )?;
            tx.execute("DELETE FROM photos_fts WHERE rowid = ?1", params![photo_id])?;
            tx.execute("DELETE FROM photo_keywords WHERE photo_id = ?1", params![photo_id])?;
            tx.execute("DELETE FROM photo_collections WHERE photo_id = ?1", params![photo_id])?;
            deleted_refs.push(DeletedMediaRef { photo_id, content_rev });
        }
    }

    refresh_folder_stats(&tx, &touched_folders)?;
    tx.commit()?;
    Ok(deleted_refs)
}

fn exec_update_curation(
    conn: &mut Connection,
    photo_id: i64,
    req: CurationUpdateRequest,
    actor_user_id: Option<i64>,
    is_owner: bool,
) -> Result<CurationUpdateResponse, AppError> {
    if !is_owner
        && (req.rating.is_some() || req.pick_flag.is_some() || req.color_label.is_some())
    {
        return Err(AppError::Forbidden(
            "only owner accounts can change star ratings, pick flags, or color labels".into(),
        ));
    }

    let tx = conn.transaction()?;
    let now = now_ms();

    let existing: Option<(String, i32, i32, Option<String>, i64, i64)> = tx
        .query_row(
            "SELECT lrc_uuid, rating, pick_flag, color_label, family_fav_count, meta_rev
             FROM photos WHERE id = ?1 AND is_deleted = 0",
            params![photo_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?;

    let Some((lrc_uuid, cur_rating, cur_pick, cur_color, cur_fav, cur_mrev)) = existing else {
        return Err(AppError::NotFound(format!("photo {photo_id} not found")));
    };

    let next_rating = req.rating.map(|r| r.clamp(0, 5)).unwrap_or(cur_rating);
    let next_pick = req.pick_flag.map(|p| p.clamp(-1, 1)).unwrap_or(cur_pick);
    let next_color = match req.color_label {
        Some(Some(ref c)) if !c.trim().is_empty() => Some(c.trim().to_string()),
        Some(_) => None,
        None => cur_color.clone(),
    };

    let next_fav = if req.toggle_favorite == Some(true) {
        if let Some(uid) = actor_user_id {
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM user_favorites WHERE user_id = ?1 AND photo_id = ?2",
                    params![uid, photo_id],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_some() {
                tx.execute(
                    "DELETE FROM user_favorites WHERE user_id = ?1 AND photo_id = ?2",
                    params![uid, photo_id],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO user_favorites (user_id, photo_id, created_at) VALUES (?1, ?2, ?3)",
                    params![uid, photo_id, now],
                )?;
            }
            tx.query_row(
                "SELECT COUNT(*) FROM user_favorites WHERE photo_id = ?1",
                params![photo_id],
                |r| r.get(0),
            )?
        } else if cur_fav > 0 {
            0
        } else {
            1
        }
    } else {
        cur_fav
    };

    let rating_ts = if req.rating.is_some() { now } else { 0 };
    let next_mrev = cur_mrev + 1;

    tx.execute(
        "UPDATE photos SET
            rating = ?1,
            rating_updated_at = CASE WHEN ?2 > 0 THEN ?2 ELSE rating_updated_at END,
            pick_flag = ?3,
            color_label = ?4,
            family_fav_count = ?5,
            meta_rev = ?6,
            updated_at = ?7
         WHERE id = ?8",
        params![
            next_rating,
            rating_ts,
            next_pick,
            next_color,
            next_fav,
            next_mrev,
            now,
            photo_id,
        ],
    )?;

    if req.rating.is_some() && next_rating != cur_rating {
        let payload = serde_json::json!({ "rating": next_rating }).to_string();
        tx.execute(
            "INSERT INTO sync_outbox (lrc_uuid, change_type, payload_json, created_at) VALUES (?1, 'rating', ?2, ?3)",
            params![lrc_uuid, payload, now],
        )?;
    }
    if req.pick_flag.is_some() && next_pick != cur_pick {
        let payload = serde_json::json!({ "pick_flag": next_pick }).to_string();
        tx.execute(
            "INSERT INTO sync_outbox (lrc_uuid, change_type, payload_json, created_at) VALUES (?1, 'pick_flag', ?2, ?3)",
            params![lrc_uuid, payload, now],
        )?;
    }
    if req.color_label.is_some() && next_color != cur_color {
        let payload = serde_json::json!({ "color_label": next_color }).to_string();
        tx.execute(
            "INSERT INTO sync_outbox (lrc_uuid, change_type, payload_json, created_at) VALUES (?1, 'color_label', ?2, ?3)",
            params![lrc_uuid, payload, now],
        )?;
    }
    if req.toggle_favorite == Some(true) {
        let payload = serde_json::json!({ "favorite": next_fav > 0 }).to_string();
        tx.execute(
            "INSERT INTO sync_outbox (lrc_uuid, change_type, payload_json, created_at) VALUES (?1, 'family_favorite', ?2, ?3)",
            params![lrc_uuid, payload, now],
        )?;
    }

    tx.commit()?;
    Ok(CurationUpdateResponse {
        id: photo_id,
        rating: next_rating,
        pick_flag: next_pick,
        color_label: next_color,
        family_fav_count: next_fav,
        meta_rev: next_mrev,
    })
}

fn exec_set_setting(conn: &mut Connection, key: &str, value: &str) -> Result<(), AppError> {
    let now = now_ms();
    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now],
    )?;
    Ok(())
}

fn exec_ack_outbox(conn: &mut Connection, seq_ids: Vec<i64>) -> Result<usize, AppError> {
    if seq_ids.is_empty() {
        return Ok(0);
    }
    let tx = conn.transaction()?;
    let now = now_ms();
    let mut acked = 0usize;
    for seq_id in seq_ids {
        acked += tx.execute(
            "UPDATE sync_outbox SET acked_at = ?1 WHERE seq_id = ?2 AND acked_at IS NULL",
            params![now, seq_id],
        )?;
    }
    tx.commit()?;
    Ok(acked)
}

fn exec_clear_outbox(conn: &mut Connection) -> Result<usize, AppError> {
    let now = now_ms();
    let cleared = conn.execute(
        "UPDATE sync_outbox SET acked_at = ?1 WHERE acked_at IS NULL",
        params![now],
    )?;
    Ok(cleared)
}

fn exec_create_user(
    conn: &mut Connection,
    username: &str,
    display_name: &str,
    role: &str,
    password_hash: &str,
    only_if_empty: bool,
) -> Result<AuthUser, AppError> {
    let clean_user = username.trim().to_lowercase();
    if clean_user.len() < 2 {
        return Err(AppError::BadRequest("username must be at least 2 characters".into()));
    }
    if !matches!(role, "owner" | "family" | "tv") {
        return Err(AppError::BadRequest("invalid role".into()));
    }
    let tx = conn.transaction()?;
    if only_if_empty {
        let count: i64 = tx.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        if count > 0 {
            return Err(AppError::BadRequest("owner account already exists".into()));
        }
    }
    let now = now_ms();
    let clean_display = if display_name.trim().is_empty() {
        clean_user.clone()
    } else {
        display_name.trim().to_string()
    };
    tx.execute(
        "INSERT INTO users (username, display_name, role, password_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![clean_user, clean_display, role, password_hash, now],
    )
    .map_err(|e| AppError::BadRequest(format!("failed to create user: {e}")))?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(AuthUser {
        id,
        username: clean_user,
        display_name: clean_display,
        role: role.to_string(),
    })
}

fn exec_delete_user(conn: &mut Connection, user_id: i64) -> Result<bool, AppError> {
    let role: Option<String> = conn
        .query_row("SELECT role FROM users WHERE id = ?1", params![user_id], |r| r.get(0))
        .optional()?;
    let Some(r) = role else {
        return Ok(false);
    };
    if r == "owner" {
        let owner_cnt: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE role = 'owner'",
            [],
            |row| row.get(0),
        )?;
        if owner_cnt <= 1 {
            return Err(AppError::BadRequest("cannot delete the last owner account".into()));
        }
    }
    let changed = conn.execute("DELETE FROM users WHERE id = ?1", params![user_id])?;
    Ok(changed > 0)
}

fn exec_create_session(
    conn: &mut Connection,
    user_id: i64,
    token_hash: &str,
    expires_at: i64,
) -> Result<(), AppError> {
    let now = now_ms();
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![token_hash, user_id, expires_at, now],
    )?;
    Ok(())
}

fn exec_delete_session(conn: &mut Connection, token_hash: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash])?;
    Ok(())
}

fn exec_create_device_pairing(
    conn: &mut Connection,
    device_name: &str,
    token_hash: &str,
    pairing_code: &str,
    expires_at: i64,
) -> Result<(), AppError> {
    let now = now_ms();
    let clean_name = if device_name.trim().is_empty() {
        "Living Room TV".to_string()
    } else {
        device_name.trim().to_string()
    };
    conn.execute(
        "INSERT INTO device_tokens (device_name, user_id, scope, token_hash, pairing_code, expires_at, created_at)
         VALUES (?1, NULL, 'client_tv', ?2, ?3, ?4, ?5)",
        params![clean_name, token_hash, pairing_code, expires_at, now],
    )?;
    Ok(())
}

fn exec_approve_device_pairing(
    conn: &mut Connection,
    user_code: &str,
    owner_id: i64,
) -> Result<bool, AppError> {
    let normalized = user_code.trim().replace(' ', "");
    let now = now_ms();
    let changed = conn.execute(
        "UPDATE device_tokens
         SET user_id = ?1, approved_at = ?2, pairing_code = NULL, expires_at = NULL
         WHERE pairing_code = ?3 AND approved_at IS NULL AND (expires_at IS NULL OR expires_at > ?2)",
        params![owner_id, now, normalized],
    )?;
    Ok(changed > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_database;
    use crate::db::queries::{
        check_manifest, count_total_photos, get_facets, get_photo_detail, get_timeline_buckets,
        list_photos,
    };
    use crate::models::{CollectionRef, ManifestCheckItem, PhotoFilterParams};

    fn sample_meta(uuid: &str) -> IngestMetadata {
        IngestMetadata {
            lrc_uuid: uuid.to_string(),
            develop_hash: Some("dev-1".into()),
            meta_hash: Some("meta-1".into()),
            captured_at: 1_786_708_800_000,
            rating: 4,
            pick_flag: 1,
            color_label: Some("Green".into()),
            folder_path: Some("2026/2026-08_Croatia".into()),
            folder_name: Some("2026-08 Croatia".into()),
            collections: vec![CollectionRef {
                lrc_id: "col-1".into(),
                name: "Favorites 2026".into(),
                is_smart: false,
            }],
            keywords: vec!["Places|Europe|Croatia".into(), "Travel".into()],
            camera_make: Some("Canon".into()),
            camera_model: Some("EOS R5".into()),
            lens: Some("RF 28-70mm F2 L USM".into()),
            focal_length_mm: Some(50.0),
            aperture: Some(2.0),
            shutter_speed: Some("1/1000".into()),
            iso: Some(200),
            gps_lat: Some(43.5),
            gps_lon: Some(16.4),
            location_city: Some("Split".into()),
            location_country: Some("Croatia".into()),
            filename: "IMG_1001.CR3".into(),
            title: Some("Adriatic Sunset".into()),
            caption: Some("Evening light".into()),
        }
    }

    #[tokio::test]
    async fn db_actor_upsert_metadata_fts_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("gallery.db");
        let pool = init_database(&db_path).unwrap();
        let writer = DbWriter::spawn(&db_path).unwrap();

        // Check WAL mode
        {
            let conn = pool.get().unwrap();
            let mode: String = conn
                .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
                .unwrap();
            assert_eq!(mode.to_lowercase(), "wal");
        }

        // Insert photo with media
        let res1 = writer
            .upsert_with_media(UpsertMediaInput {
                meta: sample_meta("uuid-1"),
                width: 3840,
                height: 2560,
                aspect_ratio: 1.5,
                thumbhash: "hash123".into(),
                dominant_hex: "#112233".into(),
                full_long_edge: 3840,
                file_size_full: 500_000,
            })
            .await
            .unwrap();
        assert_eq!(res1.content_rev, 1);
        assert_eq!(res1.meta_rev, 1);
        assert!(res1.old_content_rev.is_none());

        // Manifest check sees up_to_date vs need_metadata vs need_upload
        {
            let conn = pool.get().unwrap();
            let check = check_manifest(
                &conn,
                &[
                    ManifestCheckItem {
                        lrc_uuid: "uuid-1".into(),
                        develop_hash: Some("dev-1".into()),
                        meta_hash: Some("meta-1".into()),
                    },
                    ManifestCheckItem {
                        lrc_uuid: "uuid-unknown".into(),
                        develop_hash: Some("x".into()),
                        meta_hash: Some("y".into()),
                    },
                ],
            )
            .unwrap();
            assert_eq!(check.up_to_date, vec!["uuid-1"]);
            assert_eq!(check.need_upload, vec!["uuid-unknown"]);
        }

        // Metadata-only batch update does NOT increment content_rev
        let mut updated_meta = sample_meta("uuid-1");
        updated_meta.meta_hash = Some("meta-2".into());
        updated_meta.rating = 5;
        updated_meta.title = Some("Dalmatian Coast".into());
        let batch_res = writer.batch_upsert_metadata(vec![updated_meta]).await.unwrap();
        assert_eq!(batch_res.updated, 1);

        {
            let conn = pool.get().unwrap();
            let detail = get_photo_detail(&conn, res1.photo_id).unwrap().unwrap();
            assert_eq!(detail.content_rev, 1);
            assert_eq!(detail.meta_rev, 2);
            assert_eq!(detail.rating, 5);
            assert_eq!(detail.title.as_deref(), Some("Dalmatian Coast"));

            // FTS5 search finds updated title and ignores old removed title
            let found = list_photos(
                &conn,
                &PhotoFilterParams {
                    q: Some("Dalmatian".into()),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(found.items.len(), 1);

            let old_fts = list_photos(
                &conn,
                &PhotoFilterParams {
                    q: Some("Adriatic".into()),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(old_fts.items.len(), 0);

            let buckets = get_timeline_buckets(&conn, &PhotoFilterParams::default()).unwrap();
            assert_eq!(buckets.buckets.len(), 1);
            assert_eq!(buckets.buckets[0].ym, 202608);

            let facets = get_facets(&conn, &PhotoFilterParams::default()).unwrap();
            assert_eq!(facets.total, 1);
            assert_eq!(facets.cameras[0].label, "Canon EOS R5");
        }

        // Soft delete hides photo and removes FTS row
        let del = writer.soft_delete(vec!["uuid-1".into()]).await.unwrap();
        assert_eq!(del.len(), 1);
        let conn = pool.get().unwrap();
        assert_eq!(count_total_photos(&conn).unwrap(), 0);
        assert!(get_photo_detail(&conn, res1.photo_id).unwrap().is_none());
    }
}

