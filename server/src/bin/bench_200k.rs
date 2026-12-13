use std::time::Instant;

use lrcgallery_server::db::queries::{
    get_facets, get_timeline_buckets, list_photos,
};
use lrcgallery_server::db::{apply_pragmas, epoch_ms_to_year_ym, init_database};
use lrcgallery_server::models::PhotoFilterParams;
use rusqlite::{params, Connection};

const TOTAL_PHOTOS: usize = 200_000;
const ITERATIONS: usize = 50;

fn bench_query<F>(name: &str, mut f: F) -> (f64, f64)
where
    F: FnMut(),
{
    // 5 warmup runs
    for _ in 0..5 {
        f();
    }
    let mut times_ms = Vec::with_capacity(ITERATIONS);
    for _ in 0..ITERATIONS {
        let t0 = Instant::now();
        f();
        times_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    times_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = times_ms[ITERATIONS / 2];
    let p95 = times_ms[(ITERATIONS * 95) / 100];
    println!("{name:<32} p50={p50:>7.2} ms   p95={p95:>7.2} ms");
    (p50, p95)
}

fn main() {
    let dir_path = std::env::temp_dir().join(format!("lrcgallery_bench_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir_path);
    std::fs::create_dir_all(&dir_path).expect("temp dir");
    let db_path = dir_path.join("bench_200k.db");

    // Initialize schema & pragmas
    drop(init_database(&db_path).expect("init_database"));

    let seed_start = Instant::now();
    {
        let mut conn = Connection::open(&db_path).expect("open db");
        apply_pragmas(&conn).expect("pragmas");
        let tx = conn.transaction().expect("tx");

        for c in 0..8 {
            tx.execute(
                "INSERT INTO cameras (make, model) VALUES (?1, ?2)",
                params!["Canon", format!("EOS Model-{c}")],
            )
            .unwrap();
        }
        for l in 0..20 {
            tx.execute(
                "INSERT INTO lenses (name) VALUES (?1)",
                params![format!("RF Lens {l}mm")],
            )
            .unwrap();
        }
        for f in 0..400 {
            let year = 2012 + (f % 15);
            let city = if f % 5 == 0 { "Croatia" } else { "Alps" };
            tx.execute(
                "INSERT INTO folders (path, name, year, photo_count) VALUES (?1, ?2, ?3, 500)",
                params![
                    format!("{year}/{year}-trip-{f:03}_{city}"),
                    format!("{year} Trip {f:03} {city}"),
                    year
                ],
            )
            .unwrap();
        }
        for k in 0..50 {
            let full = if k == 0 {
                "Places|Europe|Croatia".to_string()
            } else {
                format!("Tag|Group{}|Keyword{k}", k % 5)
            };
            let leaf = full.rsplit('|').next().unwrap();
            tx.execute(
                "INSERT INTO keywords (name, full_path) VALUES (?1, ?2)",
                params![leaf, full],
            )
            .unwrap();
        }

        let mut ins_photo = tx
            .prepare_cached(
                "INSERT INTO photos (
                    lrc_uuid, content_rev, meta_rev, develop_hash, meta_hash, is_deleted,
                    captured_at, captured_year, captured_ym,
                    width, height, aspect_ratio, thumbhash, dominant_hex,
                    rating, rating_updated_at, pick_flag, color_label, family_fav_count,
                    folder_id, camera_id, lens_id,
                    focal_length_mm, aperture, shutter_speed, shutter_sec, iso,
                    filename, title, caption, full_long_edge, file_size_full, created_at, updated_at
                ) VALUES (
                    ?1, 1, 1, 'd', 'm', 0,
                    ?2, ?3, ?4,
                    3840, 2560, 1.5, '1QcSHQRnh493V4dIh4e3hA', '#445566',
                    ?5, ?2, ?6, ?7, ?8,
                    ?9, ?10, ?11,
                    50.0, 2.8, '1/500', 0.002, 400,
                    ?12, ?13, 'Sample shoot frame', 3840, 750000, ?2, ?2
                )",
            )
            .unwrap();

        let mut ins_kw = tx
            .prepare_cached("INSERT INTO photo_keywords (photo_id, keyword_id) VALUES (?1, ?2)")
            .unwrap();

        let mut ins_fts = tx
            .prepare_cached(
                "INSERT INTO photos_fts (rowid, title, caption, filename, folder_name, keywords_text, location_text)
                 VALUES (?1, ?2, 'Sample shoot frame', ?3, ?4, ?5, ?6)",
            )
            .unwrap();

        // Spread 200,000 photos across 15 years (2012..2026)
        let base_ts: i64 = 1_325_376_000_000; // 2012-01-01T00:00:00Z
        let step_ms: i64 = 2_350_000; // ~15 years across 200k photos

        for i in 0..TOTAL_PHOTOS {
            let captured_at = base_ts + (i as i64) * step_ms;
            let (year, ym) = epoch_ms_to_year_ym(captured_at);
            let rating = match i % 20 {
                0 => 5,
                1..=3 => 4,
                4..=8 => 3,
                9..=12 => 2,
                _ => 0,
            };
            let pick_flag = if i % 7 == 0 { 1 } else { 0 };
            let color_label: Option<&str> = match i % 15 {
                0 => Some("Green"),
                1 => Some("Red"),
                _ => None,
            };
            let fav_count = if i % 25 == 0 { 1 } else { 0 };
            let folder_id = ((i % 400) + 1) as i64;
            let camera_id = ((i % 8) + 1) as i64;
            let lens_id = ((i % 20) + 1) as i64;
            let kw1 = ((i % 50) + 1) as i64;
            let is_dubrovnik = i % 100 == 0;
            let is_croatia = i % 5 == 0;
            let title = if is_dubrovnik {
                format!("Dubrovnik Sunset Frame {i}")
            } else if is_croatia {
                format!("Croatia Coast Frame {i}")
            } else {
                format!("Mountain Ridge Frame {i}")
            };
            let filename = format!("IMG_{i:06}.CR3");
            let folder_name = if is_croatia {
                "Summer Croatia"
            } else {
                "Winter Alps"
            };
            let kw_text = if is_croatia {
                "Places Europe Croatia"
            } else {
                "Nature Landscape"
            };
            let loc_text = if is_dubrovnik {
                "Dubrovnik Croatia"
            } else if is_croatia {
                "Split Croatia"
            } else {
                "Zermatt Switzerland"
            };

            ins_photo
                .execute(params![
                    format!("uuid-{i:06}"),
                    captured_at,
                    year,
                    ym,
                    rating,
                    pick_flag,
                    color_label,
                    fav_count,
                    folder_id,
                    camera_id,
                    lens_id,
                    filename,
                    title,
                ])
                .unwrap();

            let photo_id = (i + 1) as i64;
            ins_kw.execute(params![photo_id, kw1]).unwrap();
            ins_fts
                .execute(params![photo_id, title, filename, folder_name, kw_text, loc_text])
                .unwrap();
        }

        drop(ins_photo);
        drop(ins_kw);
        drop(ins_fts);
        tx.commit().unwrap();
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); ANALYZE;")
            .unwrap();
    }

    let seed_sec = seed_start.elapsed().as_secs_f64();
    let db_bytes = std::fs::metadata(&db_path).unwrap().len();
    let db_mb = db_bytes as f64 / (1024.0 * 1024.0);
    println!("Seeded {TOTAL_PHOTOS} photos in {seed_sec:.2}s | DB size: {db_mb:.2} MB");

    let pool = init_database(&db_path).expect("read pool");
    let conn = pool.get().expect("conn");

    // Grab a deep cursor around row #180,000 from the end (oldest 20k)
    let deep_cursor: String = conn
        .query_row(
            "SELECT captured_at || ':' || id FROM photos WHERE is_deleted = 0 ORDER BY captured_at DESC, id DESC LIMIT 1 OFFSET 180000",
            [],
            |r| r.get(0),
        )
        .unwrap();

    let (_, p95_first) = bench_query("1. First page (100)", || {
        let res = list_photos(&conn, &PhotoFilterParams::default()).unwrap();
        assert_eq!(res.items.len(), 100);
    });

    let (_, p95_deep) = bench_query("2. Deep cursor (~180k offset)", || {
        let res = list_photos(
            &conn,
            &PhotoFilterParams {
                cursor: Some(deep_cursor.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(res.items.len(), 100);
    });

    let (_, p95_multi) = bench_query("3. Multi-facet (yr+cam+lens+4*)", || {
        let res = list_photos(
            &conn,
            &PhotoFilterParams {
                year: Some(2024),
                camera_id: Some(1),
                lens_id: Some(1),
                min_rating: Some(4),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!res.items.is_empty());
    });

    let (_, p95_fts_dubrovnik) = bench_query("4a. FTS5 (q=Dubrovnik, ~2k)", || {
        let res = list_photos(
            &conn,
            &PhotoFilterParams {
                q: Some("Dubrovnik".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(res.items.len(), 100);
    });

    let (_, p95_fts_croatia) = bench_query("4b. FTS5 (q=Croatia, 40k hits)", || {
        let res = list_photos(
            &conn,
            &PhotoFilterParams {
                q: Some("Croatia".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(res.items.len(), 100);
    });

    let (_, p95_buckets) = bench_query("5. Timeline buckets (200k)", || {
        let res = get_timeline_buckets(&conn, &PhotoFilterParams::default()).unwrap();
        assert!(!res.buckets.is_empty());
    });

    let (_, p95_facets_filtered) = bench_query("6a. Facets (year=2024)", || {
        let res = get_facets(
            &conn,
            &PhotoFilterParams {
                year: Some(2024),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(res.total > 0);
    });

    let (_, p95_facets_global) = bench_query("6b. Facets (global 200k)", || {
        let res = get_facets(&conn, &PhotoFilterParams::default()).unwrap();
        assert_eq!(res.total, TOTAL_PHOTOS as i64);
    });

    println!(
        "\nSummary p95 (ms): first={p95_first:.2}, deep={p95_deep:.2}, multi={p95_multi:.2}, fts_2k={p95_fts_dubrovnik:.2}, fts_40k={p95_fts_croatia:.2}, buckets={p95_buckets:.2}, facets_yr={p95_facets_filtered:.2}, facets_global={p95_facets_global:.2}"
    );

    assert!(p95_first < 5.0, "first page p95 too high: {p95_first}");
    assert!(p95_deep < 5.0, "deep cursor p95 too high: {p95_deep}");
    assert!(p95_multi < 10.0, "multi-facet p95 too high: {p95_multi}");
    assert!(p95_fts_dubrovnik < 15.0, "fts5 realistic p95 too high: {p95_fts_dubrovnik}");
    assert!(p95_buckets < 15.0, "buckets p95 too high: {p95_buckets}");
    assert!(p95_facets_filtered < 25.0, "filtered facets p95 too high: {p95_facets_filtered}");

    drop(conn);
    drop(pool);
    let _ = std::fs::remove_dir_all(&dir_path);
}
