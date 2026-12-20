use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, RwLock};

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use lrcgallery_server::db::init_database;
use lrcgallery_server::db::writer::DbWriter;
use lrcgallery_server::media::pipeline::MediaPipeline;
use lrcgallery_server::media::{disk_path, MediaTier};
use lrcgallery_server::models::{
    AdminStatusResponse, AuthStatusResponse, BackupTriggerResponse, BatchMetadataRequest,
    CollectionRef, CurationUpdateRequest, CurationUpdateResponse, DeletionsRequest,
    DeviceCodeResponse, DevicePollResponse, IngestMetadata, IngestPhotoResponse,
    IngestUuidsResponse, ManifestCheckItem,
    ManifestCheckRequest, ManifestCheckResponse, OutboxResponse, PhotoDetail, PhotoPageResponse,
    ZipExportRequest,
};
use lrcgallery_server::routes::{build_router, AppState};
use tempfile::TempDir;
use tokio::sync::broadcast;
use tower::ServiceExt;

fn setup_app() -> (axum::Router, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("db/gallery.db");
    let backup_dir = dir.path().join("db/backups");
    let media_root = dir.path().join("media");
    let web_dist = dir.path().join("web_dist");
    std::fs::create_dir_all(&media_root).unwrap();
    std::fs::create_dir_all(&web_dist).unwrap();
    std::fs::write(web_dist.join("index.html"), "<!doctype html><html><body>LRCGallery SPA</body></html>").unwrap();

    let read_pool = init_database(&db_path).unwrap();
    let writer = DbWriter::spawn(&db_path).unwrap();
    let pipeline = MediaPipeline::new(2);
    let (events_tx, _) = broadcast::channel(64);

    let state = AppState {
        read_pool,
        writer,
        pipeline,
        db_path,
        media_root,
        backup_dir,
        backup_retention_days: 14,
        back_sync_default: false,
        sync_token: Arc::new("secret-test-token".to_string()),
        max_upload_bytes: 32 * 1024 * 1024,
        write_gen: Arc::new(AtomicU64::new(0)),
        facet_cache: Arc::new(RwLock::new(HashMap::new())),
        web_dist_dir: Some(web_dist),
        events_tx,
    };

    (build_router(state), dir)
}

fn make_test_jpeg(w: u16, h: u16) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for y in 0..h {
        for x in 0..w {
            rgb.push(((x as u32 * 255) / w.max(1) as u32) as u8);
            rgb.push(((y as u32 * 255) / h.max(1) as u32) as u8);
            rgb.push(96);
        }
    }
    let mut out = Vec::new();
    let enc = jpeg_encoder::Encoder::new(&mut out, 85);
    enc.encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

fn build_multipart_body(boundary: &str, meta_json: &str, jpeg: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"metadata\"\r\nContent-Type: application/json\r\n\r\n{meta_json}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"photo.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(jpeg);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

fn sample_metadata(uuid: &str) -> IngestMetadata {
    IngestMetadata {
        lrc_uuid: uuid.to_string(),
        develop_hash: Some("dev-v1".into()),
        meta_hash: Some("meta-v1".into()),
        captured_at: 1_786_708_800_000,
        rating: 4,
        pick_flag: 1,
        color_label: Some("Green".into()),
        folder_path: Some("2026/2026-08_Croatia".into()),
        folder_name: Some("2026-08 Croatia".into()),
        collections: vec![CollectionRef {
            lrc_id: "col-summer".into(),
            name: "Summer Trips".into(),
            is_smart: false,
        }],
        keywords: vec!["Places|Europe|Croatia".into(), "Family".into()],
        camera_make: Some("Canon".into()),
        camera_model: Some("EOS R5".into()),
        lens: Some("RF 50mm F1.2 L USM".into()),
        focal_length_mm: Some(50.0),
        aperture: Some(1.4),
        shutter_speed: Some("1/1000".into()),
        iso: Some(100),
        gps_lat: Some(43.51),
        gps_lon: Some(16.44),
        location_city: Some("Split".into()),
        location_country: Some("Croatia".into()),
        filename: "IMG_4821.CR3".into(),
        title: Some("Old Town Harbor".into()),
        caption: Some("Golden hour".into()),
    }
}

async fn read_json<T: serde::de::DeserializeOwned>(resp: axum::response::Response) -> T {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn end_to_end_ingest_browse_metadata_reedit_and_delete() {
    let (app, tmp) = setup_app();
    let auth = "Bearer secret-test-token";

    let public_health_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(public_health_resp.status(), StatusCode::OK);
    let public_health_body: serde_json::Value = read_json(public_health_resp).await;
    assert_eq!(public_health_body["status"], "ok");

    // 1. Unauthorized ingest is rejected; authorized health succeeds
    let unauth_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ingest/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

    let health_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ingest/health")
                .header(header::AUTHORIZATION, auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_resp.status(), StatusCode::OK);

    // 2. Check manifest returns need_upload for unknown UUID
    let check_req = serde_json::to_string(&ManifestCheckRequest {
        items: vec![ManifestCheckItem {
            lrc_uuid: "lrc-1".into(),
            develop_hash: Some("dev-v1".into()),
            meta_hash: Some("meta-v1".into()),
        }],
    })
    .unwrap();
    let check_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/check")
                .header(header::AUTHORIZATION, auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(check_req))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(check_resp.status(), StatusCode::OK);
    let check_body: ManifestCheckResponse = read_json(check_resp).await;
    assert_eq!(check_body.need_upload, vec!["lrc-1"]);

    // 3. Multipart POST /ingest/photos/lrc-1 (LrC-compatible POST) creates photo + 3 sharded files
    let jpeg_2560 = make_test_jpeg(2560, 1707);
    let meta = sample_metadata("lrc-1");
    let boundary = "----LRCGalleryBoundary";
    let mp_body = build_multipart_body(boundary, &serde_json::to_string(&meta).unwrap(), &jpeg_2560);

    let upload_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/photos/lrc-1")
                .header(header::AUTHORIZATION, auth)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(mp_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_resp.status(), StatusCode::OK);
    let uploaded: IngestPhotoResponse = read_json(upload_resp).await;
    assert_eq!(uploaded.content_rev, 1);
    assert_eq!(uploaded.full_long_edge, 2560);

    let media_root = tmp.path().join("media");
    assert!(disk_path(&media_root, MediaTier::Full, uploaded.id, 1).exists());
    assert!(disk_path(&media_root, MediaTier::View, uploaded.id, 1).exists());
    assert!(disk_path(&media_root, MediaTier::Thumb, uploaded.id, 1).exists());

    // Browse endpoints + static /media serving with immutable Cache-Control
    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/photos?min_rating=4")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let page: PhotoPageResponse = read_json(list_resp).await;
    assert_eq!(page.items.len(), 1);
    assert!(!page.items[0].full_url.is_empty());
    assert!(page.items[0].full_url.ends_with(".jpg"));

    let detail_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/photos/{}", uploaded.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_resp.status(), StatusCode::OK);
    let detail: PhotoDetail = read_json(detail_resp).await;
    assert_eq!(detail.collections.len(), 1);
    assert_eq!(detail.keywords.len(), 2);

    let media_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&uploaded.thumb_url)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(media_resp.status(), StatusCode::OK);
    assert_eq!(
        media_resp
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("public, max-age=31536000, immutable")
    );

    for ep in [
        "/api/v1/timeline/buckets",
        "/api/v1/facets",
        "/api/v1/folders",
        "/api/v1/collections",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(ep).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "endpoint {ep} failed");
    }

    // 4. Metadata-only batch update does NOT increment content_rev
    let mut meta2 = sample_metadata("lrc-1");
    meta2.meta_hash = Some("meta-v2".into());
    meta2.rating = 5;
    meta2.title = Some("Dubrovnik Sunset".into());
    let batch_body = serde_json::to_string(&BatchMetadataRequest { items: vec![meta2] }).unwrap();

    let batch_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/metadata/batch")
                .header(header::AUTHORIZATION, auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(batch_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(batch_resp.status(), StatusCode::OK);

    let fts_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/photos?q=Dubrovnik")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let fts_page: PhotoPageResponse = read_json(fts_resp).await;
    assert_eq!(fts_page.items.len(), 1);
    assert_eq!(fts_page.items[0].content_rev, 1);
    assert_eq!(fts_page.items[0].meta_rev, 2);
    assert_eq!(fts_page.items[0].rating, 5);

    // 5. Re-upload via PUT increments content_rev to 2 and removes r1 files
    let mut meta3 = sample_metadata("lrc-1");
    meta3.develop_hash = Some("dev-v2".into());
    let jpeg_3840 = make_test_jpeg(3840, 2560);
    let mp_body_v2 = build_multipart_body(boundary, &serde_json::to_string(&meta3).unwrap(), &jpeg_3840);
    let reupload_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/ingest/photos/lrc-1")
                .header(header::AUTHORIZATION, auth)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(mp_body_v2))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reupload_resp.status(), StatusCode::OK);
    let reuploaded: IngestPhotoResponse = read_json(reupload_resp).await;
    assert_eq!(reuploaded.content_rev, 2);
    assert_eq!(reuploaded.full_long_edge, 3840);
    assert!(!disk_path(&media_root, MediaTier::Thumb, uploaded.id, 1).exists());
    assert!(disk_path(&media_root, MediaTier::Thumb, uploaded.id, 2).exists());

    // 5b. Curation update writes rating/pick_flag/favorite + outbox rows
    let cur_body = serde_json::to_string(&CurationUpdateRequest {
        rating: Some(3),
        pick_flag: Some(1),
        color_label: Some(Some("Blue".into())),
        toggle_favorite: Some(true),
    })
    .unwrap();
    let cur_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/photos/{}/curation", uploaded.id))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(cur_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cur_resp.status(), StatusCode::OK);
    let cur: CurationUpdateResponse = read_json(cur_resp).await;
    assert_eq!(cur.rating, 3);
    assert_eq!(cur.color_label.as_deref(), Some("Blue"));
    assert_eq!(cur.family_fav_count, 1);

    // 5c. Single photo download (?size=full & ?size=view)
    let dl_full = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/photos/{}/download?size=full", uploaded.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dl_full.status(), StatusCode::OK);
    assert_eq!(
        dl_full.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
        Some("image/jpeg")
    );
    let dl_full_bytes = dl_full.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(dl_full_bytes.as_ref(), jpeg_3840.as_slice());

    let dl_view = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/photos/{}/download?size=view", uploaded.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dl_view.status(), StatusCode::OK);
    assert_eq!(
        dl_view.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
        Some("image/webp")
    );

    // 5d. Streaming ZIP export
    let zip_body = serde_json::to_string(&ZipExportRequest {
        photo_ids: Some(vec![uploaded.id]),
        size: Some("full".into()),
        ..Default::default()
    })
    .unwrap();
    let zip_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/exports/zip")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(zip_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(zip_resp.status(), StatusCode::OK);
    assert_eq!(
        zip_resp.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
        Some("application/zip")
    );
    let zip_bytes = zip_resp.into_body().collect().await.unwrap().to_bytes();
    assert!(zip_bytes.starts_with(b"PK\x03\x04"));
    assert!(zip_bytes.windows(12).any(|w| w == b"IMG_4821.jpg"));

    // 5e. Static SPA index.html fallback served cleanly
    let spa_resp = app
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(spa_resp.status(), StatusCode::OK);
    let spa_bytes = spa_resp.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&spa_bytes).contains("LRCGallery SPA"));

    // 5f. Active UUIDs endpoint lists lrc-1 prior to deletion
    let uuids_before_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ingest/uuids")
                .header(header::AUTHORIZATION, auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(uuids_before_resp.status(), StatusCode::OK);
    let uuids_before: IngestUuidsResponse = read_json(uuids_before_resp).await;
    assert_eq!(uuids_before.lrc_uuids, vec!["lrc-1"]);

    // 6. Deletions hide photo and remove its media files
    let del_body = serde_json::to_string(&DeletionsRequest {
        lrc_uuids: vec!["lrc-1".into()],
    })
    .unwrap();
    let del_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/deletions")
                .header(header::AUTHORIZATION, auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(del_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_resp.status(), StatusCode::OK);
    assert!(!disk_path(&media_root, MediaTier::Full, uploaded.id, 2).exists());

    let uuids_after_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ingest/uuids")
                .header(header::AUTHORIZATION, auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(uuids_after_resp.status(), StatusCode::OK);
    let uuids_after: IngestUuidsResponse = read_json(uuids_after_resp).await;
    assert!(uuids_after.lrc_uuids.is_empty());

    let after_del = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/photos")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let after_page: PhotoPageResponse = read_json(after_del).await;
    assert!(after_page.items.is_empty());

    // 7. OpenAPI 3.1 schema is served cleanly
    let oapi_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(oapi_resp.status(), StatusCode::OK);
    let oapi_json: serde_json::Value = read_json(oapi_resp).await;
    assert_eq!(oapi_json["openapi"], "3.1.0");
    assert!(oapi_json["paths"]["/api/v1/photos"].is_object());
    assert!(oapi_json["paths"]["/api/v1/ingest/photos/{lrc_uuid}"].is_object());
}

fn extract_cookie_pair(resp: &axum::response::Response) -> String {
    let raw = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    raw.split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn phase3_auth_outbox_killswitch_tv_pairing_and_backup() {
    let (app, tmp) = setup_app();
    let sync_auth = "Bearer secret-test-token";

    // Upload one photo first (pre-setup mode)
    let jpeg = make_test_jpeg(1200, 800);
    let meta = sample_metadata("lrc-p3-1");
    let boundary = "----P3Boundary";
    let mp_body = build_multipart_body(boundary, &serde_json::to_string(&meta).unwrap(), &jpeg);
    let up = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/photos/lrc-p3-1")
                .header(header::AUTHORIZATION, sync_auth)
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(mp_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up.status(), StatusCode::OK);
    let uploaded: IngestPhotoResponse = read_json(up).await;

    // 1. Mutate rating before enabling back-sync; outbox pull MUST stay empty because kill switch is OFF
    let cur = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/photos/{}/curation", uploaded.id))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"rating":5}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cur.status(), StatusCode::OK);

    let outbox_off = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/sync/outbox")
                .header(header::AUTHORIZATION, sync_auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(outbox_off.status(), StatusCode::OK);
    let outbox_off_body: OutboxResponse = read_json(outbox_off).await;
    assert!(!outbox_off_body.back_sync_enabled);
    assert!(outbox_off_body.items.is_empty());

    // 2. Setup Owner -> anonymous GET /photos now returns 401; Owner cookie succeeds
    let setup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"owner","display_name":"Owner","password":"strongpassword"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup_resp.status(), StatusCode::OK);
    let owner_cookie = extract_cookie_pair(&setup_resp);
    let setup_json: AuthStatusResponse = read_json(setup_resp).await;
    assert!(!setup_json.setup_required);
    assert!(setup_json.auth_enforced);
    assert_eq!(setup_json.user.as_ref().unwrap().role, "owner");

    let anon_photos = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/photos").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(anon_photos.status(), StatusCode::UNAUTHORIZED);

    let owner_photos = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/photos")
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(owner_photos.status(), StatusCode::OK);

    // 3. Create Family user -> rating edit returns 403, toggle_favorite returns 200
    let mk_fam = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/admin/users")
                .header(header::COOKIE, &owner_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"username":"anna","display_name":"Anna","password":"familypassword","role":"family"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mk_fam.status(), StatusCode::OK);

    let fam_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"username":"anna","password":"familypassword"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fam_login.status(), StatusCode::OK);
    let fam_cookie = extract_cookie_pair(&fam_login);

    let fam_rate_403 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/photos/{}/curation", uploaded.id))
                .header(header::COOKIE, &fam_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"rating":2}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fam_rate_403.status(), StatusCode::FORBIDDEN);

    let fam_fav_200 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/photos/{}/curation", uploaded.id))
                .header(header::COOKIE, &fam_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"toggle_favorite":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fam_fav_200.status(), StatusCode::OK);
    let fam_cur: CurationUpdateResponse = read_json(fam_fav_200).await;
    assert_eq!(fam_cur.family_fav_count, 1);

    // 4. TV PIN pairing flow
    let code_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/device/code")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"device_name":"Living Room Apple TV"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(code_resp.status(), StatusCode::OK);
    let codes: DeviceCodeResponse = read_json(code_resp).await;

    let poll_pending = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/device/poll")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"device_code":"{}"}}"#, codes.device_code)))
                .unwrap(),
        )
        .await
        .unwrap();
    let poll1: DevicePollResponse = read_json(poll_pending).await;
    assert_eq!(poll1.status, "pending");

    let approve_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/device/approve")
                .header(header::COOKIE, &owner_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"user_code":"{}"}}"#, codes.user_code)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_resp.status(), StatusCode::OK);

    let poll_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/device/poll")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(r#"{{"device_code":"{}"}}"#, codes.device_code)))
                .unwrap(),
        )
        .await
        .unwrap();
    let poll2: DevicePollResponse = read_json(poll_ok).await;
    assert_eq!(poll2.status, "approved");
    let tv_token = poll2.token.unwrap();

    let tv_photos = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/photos")
                .header(header::AUTHORIZATION, format!("Bearer {tv_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tv_photos.status(), StatusCode::OK);

    // 5. Owner flips back_sync_enabled -> outbox now returns queued changes -> ack clears them
    let enable_bs = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/admin/settings")
                .header(header::COOKIE, &owner_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"back_sync_enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enable_bs.status(), StatusCode::OK);
    let admin_state: AdminStatusResponse = read_json(enable_bs).await;
    assert!(admin_state.back_sync_enabled);
    assert_eq!(admin_state.pending_outbox, 2);

    let outbox_on = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/sync/outbox")
                .header(header::AUTHORIZATION, sync_auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let outbox_on_body: OutboxResponse = read_json(outbox_on).await;
    assert!(outbox_on_body.back_sync_enabled);
    assert_eq!(outbox_on_body.items.len(), 2);

    let seq_ids: Vec<i64> = outbox_on_body.items.iter().map(|it| it.seq_id).collect();
    let ack_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/sync/outbox/ack")
                .header(header::AUTHORIZATION, sync_auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::json!({ "seq_ids": seq_ids }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ack_resp.status(), StatusCode::OK);

    let outbox_empty = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/sync/outbox")
                .header(header::AUTHORIZATION, sync_auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let outbox_empty_body: OutboxResponse = read_json(outbox_empty).await;
    assert!(outbox_empty_body.items.is_empty());

    // 6. Backup endpoint creates SQLite VACUUM INTO snapshot
    let bkp_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/admin/backup")
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bkp_resp.status(), StatusCode::OK);
    let bkp_body: BackupTriggerResponse = read_json(bkp_resp).await;
    assert!(tmp.path().join("db/backups").join(&bkp_body.filename).is_file());

    // 7. SSE events endpoint returns text/event-stream
    let sse_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/events")
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    assert!(sse_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("text/event-stream"));
}

#[tokio::test]
async fn webdav_readonly_browsing_and_auth() {
    use base64::engine::general_purpose::STANDARD as BASE64;
    use base64::Engine;

    let (app, _tmp) = setup_app();
    let sync_auth = "Bearer secret-test-token";
    let boundary = "----LrcWebDavTestBoundary";
    let jpeg_keep = make_test_jpeg(800, 600);
    let jpeg_reject = make_test_jpeg(640, 480);

    // 1. Ingest a 5-star kept photo + a rejected photo
    let mut meta_keep = sample_metadata("dav-keep");
    meta_keep.rating = 5;
    meta_keep.pick_flag = 1;
    let body_keep = build_multipart_body(boundary, &serde_json::to_string(&meta_keep).unwrap(), &jpeg_keep);
    let r_keep = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/photos/dav-keep")
                .header(header::AUTHORIZATION, sync_auth)
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(body_keep))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_keep.status(), StatusCode::OK);
    let kept: IngestPhotoResponse = read_json(r_keep).await;

    // Favorite the kept photo so /webdav/Favorites/ is populated
    let fav_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/photos/{}/curation", kept.id))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::to_string(&CurationUpdateRequest {
                        rating: None,
                        pick_flag: None,
                        color_label: None,
                        toggle_favorite: Some(true),
                    })
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fav_resp.status(), StatusCode::OK);

    let mut meta_rej = sample_metadata("dav-rej");
    meta_rej.pick_flag = -1;
    meta_rej.filename = "REJECTED_SHOT.CR3".into();
    let body_rej = build_multipart_body(boundary, &serde_json::to_string(&meta_rej).unwrap(), &jpeg_reject);
    let r_rej = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/photos/dav-rej")
                .header(header::AUTHORIZATION, sync_auth)
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(body_rej))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_rej.status(), StatusCode::OK);
    let rejected: IngestPhotoResponse = read_json(r_rej).await;

    // 2. Root OPTIONS / and PROPFIND / work for WebDAV root-probing clients, plus OPTIONS /webdav/
    let root_opt_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(root_opt_resp.status(), StatusCode::OK);
    assert_eq!(root_opt_resp.headers().get("dav").unwrap(), "1");

    let propfind = Method::from_bytes(b"PROPFIND").unwrap();
    let root_probe_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(propfind.clone())
                .uri("/")
                .header("Depth", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(root_probe_resp.status(), StatusCode::MULTI_STATUS);
    let root_probe_xml = String::from_utf8(
        root_probe_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(root_probe_xml.contains("<d:href>/</d:href>"));
    assert!(root_probe_xml.contains("<d:href>/webdav/</d:href>"));
    assert!(root_probe_xml.contains("<d:creationdate>"));

    let opt_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/webdav/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(opt_resp.status(), StatusCode::OK);
    assert_eq!(opt_resp.headers().get("dav").unwrap(), "1");

    // 3. PROPFIND /webdav/ returns 207 with root collections
    let root_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(propfind.clone())
                .uri("/webdav/")
                .header("Depth", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(root_resp.status(), StatusCode::MULTI_STATUS);
    let root_xml = String::from_utf8(root_resp.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(root_xml.contains("/webdav/Events/"));
    assert!(root_xml.contains("/webdav/Favorites/"));
    assert!(root_xml.contains("/webdav/5%20Stars/"));
    assert!(root_xml.contains("/webdav/Recent/"));

    // 4. PROPFIND /webdav/Recent/ includes kept photo and excludes rejected photo
    let recent_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(propfind.clone())
                .uri("/webdav/Recent/")
                .header("Depth", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(recent_resp.status(), StatusCode::MULTI_STATUS);
    let recent_xml = String::from_utf8(recent_resp.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    let kept_href_suffix = format!("_{}.jpg", kept.id);
    let rej_href_suffix = format!("_{}.jpg", rejected.id);
    assert!(recent_xml.contains(&kept_href_suffix));
    assert!(!recent_xml.contains(&rej_href_suffix));

    // 4b. Random sort returns matching non-rejected photos with next_cursor = None
    let rand_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/photos?sort=random&limit=10")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rand_resp.status(), StatusCode::OK);
    let rand_page: PhotoPageResponse = read_json(rand_resp).await;
    assert!(rand_page.next_cursor.is_none());
    assert!(rand_page.items.iter().any(|p| p.id == kept.id));
    assert!(!rand_page.items.iter().any(|p| p.id == rejected.id));

    // 4c. Selectable sort orders (date_desc default, date_asc, updated_desc, rating_desc) + keyset cursor paging
    let mut meta_old = sample_metadata("dav-old");
    meta_old.captured_at = meta_keep.captured_at - 86_400_000 * 10;
    meta_old.rating = 2;
    meta_old.pick_flag = 0;
    let body_old = build_multipart_body(boundary, &serde_json::to_string(&meta_old).unwrap(), &jpeg_keep);
    let r_old = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingest/photos/dav-old")
                .header(header::AUTHORIZATION, sync_auth)
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(body_old))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_old.status(), StatusCode::OK);
    let older: IngestPhotoResponse = read_json(r_old).await;

    let date_desc: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(Request::builder().uri("/api/v1/photos?sort=date_desc").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(date_desc.items.last().unwrap().id, older.id);

    let date_asc_p1: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(Request::builder().uri("/api/v1/photos?sort=date_asc&limit=1").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(date_asc_p1.items[0].id, older.id);
    let cur = date_asc_p1.next_cursor.expect("date_asc should have next_cursor");
    let date_asc_p2: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/photos?sort=date_asc&limit=1&cursor={cur}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_ne!(date_asc_p2.items[0].id, older.id);

    let updated_desc: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(Request::builder().uri("/api/v1/photos?sort=updated_desc").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(updated_desc.items[0].id, older.id);

    let rating_p1: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(Request::builder().uri("/api/v1/photos?sort=rating_desc&limit=1").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(rating_p1.items[0].id, kept.id);
    let rcur = rating_p1.next_cursor.expect("rating_desc should have next_cursor");
    let rating_p2: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/photos?sort=rating_desc&limit=1&cursor={rcur}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(rating_p2.items[0].id, rejected.id);
    let rcur2 = rating_p2.next_cursor.expect("rating_desc p2 should have next_cursor");
    let rating_p3: PhotoPageResponse = read_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/photos?sort=rating_desc&limit=1&cursor={rcur2}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(rating_p3.items[0].id, older.id);

    // Extract exact href for kept file
    let start_pos = recent_xml.find("/webdav/Recent/2").unwrap();
    let end_pos = recent_xml[start_pos..].find("</d:href>").unwrap() + start_pos;
    let file_href = &recent_xml[start_pos..end_pos];

    // 5. GET, HEAD, and byte Range on file_href return exact full JPEG bytes
    let get_resp = app
        .clone()
        .oneshot(Request::builder().uri(file_href).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(get_resp.status(), StatusCode::OK);
    assert_eq!(get_resp.headers().get(header::CONTENT_TYPE).unwrap(), "image/jpeg");
    let full_bytes = get_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(full_bytes.as_ref(), jpeg_keep.as_slice());

    let range_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(file_href)
                .header(header::RANGE, "bytes=0-15")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    let partial = range_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(partial.as_ref(), &jpeg_keep[..16]);

    // 6. Read-only write protection returns 405 Method Not Allowed
    let del_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(file_href)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_resp.status(), StatusCode::METHOD_NOT_ALLOWED);

    // 7. After Owner setup, WebDAV enforces HTTP Basic Auth
    let setup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/setup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"username":"owner","display_name":"Owner","password":"owner-pass-123"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup_resp.status(), StatusCode::OK);

    let unauth_dav = app
        .clone()
        .oneshot(
            Request::builder()
                .method(propfind.clone())
                .uri("/webdav/")
                .header("Depth", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_dav.status(), StatusCode::UNAUTHORIZED);
    assert!(unauth_dav
        .headers()
        .get(header::WWW_AUTHENTICATE)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("Basic"));

    let basic_cred = BASE64.encode("owner:owner-pass-123");
    let auth_dav = app
        .oneshot(
            Request::builder()
                .method(propfind)
                .uri("/webdav/")
                .header(header::AUTHORIZATION, format!("Basic {basic_cred}"))
                .header("Depth", "1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auth_dav.status(), StatusCode::MULTI_STATUS);
}
