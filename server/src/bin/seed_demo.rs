use std::path::PathBuf;

use bytes::Bytes;
use lrcgallery_server::db::init_database;
use lrcgallery_server::db::queries::count_total_photos;
use lrcgallery_server::db::writer::{DbWriter, UpsertMediaInput};
use lrcgallery_server::media::pipeline::MediaPipeline;
use lrcgallery_server::media::{disk_path, write_atomic, MediaTier};
use lrcgallery_server::models::{CollectionRef, CurationUpdateRequest, IngestMetadata};

struct SceneSpec {
    title: &'static str,
    caption: &'static str,
    folder_path: &'static str,
    folder_name: &'static str,
    city: &'static str,
    country: &'static str,
    lens: &'static str,
    focal_mm: f64,
    aperture: f64,
    shutter: &'static str,
    iso: i32,
    rating: i32,
    pick_flag: i32,
    color_label: Option<&'static str>,
    favorite: bool,
    width: u16,
    height: u16,
    captured_at: i64,
    sky_top: [f32; 3],
    sky_bot: [f32; 3],
    ground: [f32; 3],
    sun_color: [f32; 3],
    sun_x: f32,
    sun_y: f32,
    aurora: bool,
    keywords: &'static [&'static str],
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn render_scene_jpeg(spec: &SceneSpec, seed: usize) -> Bytes {
    let w = spec.width as usize;
    let h = spec.height as usize;
    let mut rgb = Vec::with_capacity(w * h * 3);

    let horizon_base = 0.56 + ((seed % 3) as f32) * 0.04;
    let phase = (seed as f32) * 0.85;
    let sun_r = 0.075 + ((seed % 4) as f32) * 0.015;

    for y in 0..h {
        let ny = y as f32 / (h.max(1) as f32);
        for x in 0..w {
            let nx = x as f32 / (w.max(1) as f32);

            // Layered mountain ridge contour
            let ridge1 = horizon_base
                - 0.09 * (nx * 5.2 + phase).sin().abs()
                - 0.03 * (nx * 13.0 + phase * 1.7).cos();
            let ridge2 = (horizon_base + 0.08)
                - 0.05 * (nx * 7.5 + phase * 2.1).cos().abs();

            let mut r: f32;
            let mut g: f32;
            let mut b: f32;

            if ny < ridge1 {
                let t = (ny / ridge1.max(0.01)).clamp(0.0, 1.0);
                r = lerp(spec.sky_top[0], spec.sky_bot[0], t);
                g = lerp(spec.sky_top[1], spec.sky_bot[1], t);
                b = lerp(spec.sky_top[2], spec.sky_bot[2], t);

                // Optional aurora ribbons or soft cloud bands
                if spec.aurora {
                    let wave = (nx * 9.0 + ny * 6.0 + phase).sin() * 0.5 + 0.5;
                    let band = (1.0 - ((ny - 0.28).abs() * 4.2)).clamp(0.0, 1.0);
                    r += 25.0 * wave * band;
                    g += 165.0 * wave * band;
                    b += 110.0 * wave * band;
                } else {
                    let cloud = ((nx * 8.0 + phase).sin() * (ny * 12.0).cos()).max(0.0);
                    r += 18.0 * cloud;
                    g += 16.0 * cloud;
                    b += 14.0 * cloud;
                }

                // Sun / moon disc + soft atmospheric halo
                let dx = (nx - spec.sun_x) * (w as f32 / h as f32);
                let dy = ny - spec.sun_y;
                let dist = (dx * dx + dy * dy).sqrt();
                let halo = (-dist * 5.5).exp();
                r += spec.sun_color[0] * halo * 0.55;
                g += spec.sun_color[1] * halo * 0.55;
                b += spec.sun_color[2] * halo * 0.55;
                if dist < sun_r {
                    let core = (1.0 - dist / sun_r).powf(0.45);
                    r = lerp(r, spec.sun_color[0], core);
                    g = lerp(g, spec.sun_color[1], core);
                    b = lerp(b, spec.sun_color[2], core);
                }
            } else if ny < ridge2 {
                // Midground misty ridge
                let depth = ((ny - ridge1) / (ridge2 - ridge1).max(0.01)).clamp(0.0, 1.0);
                r = lerp(spec.sky_bot[0] * 0.55 + spec.ground[0] * 0.45, spec.ground[0] * 0.85, depth);
                g = lerp(spec.sky_bot[1] * 0.55 + spec.ground[1] * 0.45, spec.ground[1] * 0.85, depth);
                b = lerp(spec.sky_bot[2] * 0.55 + spec.ground[2] * 0.45, spec.ground[2] * 0.85, depth);
            } else {
                // Foreground terrain / water reflection
                let fg = ((ny - ridge2) / (1.0 - ridge2).max(0.01)).clamp(0.0, 1.0);
                let ripple = (nx * 24.0 + ny * 40.0 + phase).sin() * 0.04;
                r = lerp(spec.ground[0] * 0.8, spec.ground[0] * 0.32, fg) + spec.sun_color[0] * ripple.max(0.0);
                g = lerp(spec.ground[1] * 0.8, spec.ground[1] * 0.32, fg) + spec.sun_color[1] * ripple.max(0.0);
                b = lerp(spec.ground[2] * 0.8, spec.ground[2] * 0.32, fg) + spec.sun_color[2] * ripple.max(0.0);
            }

            rgb.push(r.clamp(0.0, 255.0) as u8);
            rgb.push(g.clamp(0.0, 255.0) as u8);
            rgb.push(b.clamp(0.0, 255.0) as u8);
        }
    }

    let mut out = Vec::new();
    let enc = jpeg_encoder::Encoder::new(&mut out, 88);
    enc.encode(&rgb, spec.width, spec.height, jpeg_encoder::ColorType::Rgb)
        .expect("jpeg encode");
    Bytes::from(out)
}

#[tokio::main]
async fn main() {
    let reset = std::env::args().any(|a| a == "--reset");
    let db_path = PathBuf::from(
        std::env::var("DB_PATH").unwrap_or_else(|_| "./data/db/gallery.db".to_string()),
    );
    let media_root = PathBuf::from(
        std::env::var("MEDIA_ROOT").unwrap_or_else(|_| "./data/media".to_string()),
    );

    if reset {
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_file(format!("{}-wal", db_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", db_path.display()));
        let _ = std::fs::remove_dir_all(&media_root);
    }

    std::fs::create_dir_all(&media_root).expect("create media_root");
    let pool = init_database(&db_path).expect("init db");

    {
        let conn = pool.get().expect("db conn");
        let existing = count_total_photos(&conn).expect("count");
        if existing > 0 && !reset {
            println!("Database already contains {existing} photos (pass --reset to re-seed).");
            return;
        }
    }

    let writer = DbWriter::spawn(&db_path).expect("writer");
    let pipeline = MediaPipeline::new(2);

    let scenes: Vec<SceneSpec> = vec![
        SceneSpec {
            title: "Dubrovnik Golden Harbor",
            caption: "Warm Adriatic evening over the old stone breakwater.",
            folder_path: "2026/2026-08_Croatia", folder_name: "2026-08 Croatia",
            city: "Dubrovnik", country: "Croatia",
            lens: "RF 28-70mm F2 L USM", focal_mm: 50.0, aperture: 2.0, shutter: "1/800", iso: 100,
            rating: 5, pick_flag: 1, color_label: Some("Green"), favorite: true,
            width: 1800, height: 1200, captured_at: 1_786_824_000_000,
            sky_top: [44.0, 56.0, 118.0], sky_bot: [244.0, 148.0, 88.0], ground: [34.0, 58.0, 82.0], sun_color: [255.0, 224.0, 138.0],
            sun_x: 0.68, sun_y: 0.34, aurora: false, keywords: &["Places|Europe|Croatia", "Golden Hour", "Family"],
        },
        SceneSpec {
            title: "Hvar Cove Sailboat",
            caption: "Calm turquoise anchorage before dusk.",
            folder_path: "2026/2026-08_Croatia", folder_name: "2026-08 Croatia",
            city: "Hvar", country: "Croatia",
            lens: "RF 70-200mm F2.8 L IS USM", focal_mm: 135.0, aperture: 2.8, shutter: "1/1250", iso: 160,
            rating: 4, pick_flag: 1, color_label: Some("Blue"), favorite: true,
            width: 1200, height: 1800, captured_at: 1_786_737_600_000,
            sky_top: [28.0, 92.0, 168.0], sky_bot: [158.0, 212.0, 232.0], ground: [18.0, 84.0, 116.0], sun_color: [255.0, 244.0, 200.0],
            sun_x: 0.35, sun_y: 0.24, aurora: false, keywords: &["Places|Europe|Croatia", "Sea"],
        },
        SceneSpec {
            title: "Korčula Twilight Pier",
            caption: "Violet dusk settling across the channel.",
            folder_path: "2026/2026-08_Croatia", folder_name: "2026-08 Croatia",
            city: "Korčula", country: "Croatia",
            lens: "RF 50mm F1.2 L USM", focal_mm: 50.0, aperture: 1.4, shutter: "1/250", iso: 400,
            rating: 5, pick_flag: 1, color_label: Some("Purple"), favorite: false,
            width: 1920, height: 1080, captured_at: 1_786_651_200_000,
            sky_top: [32.0, 24.0, 74.0], sky_bot: [216.0, 108.0, 146.0], ground: [24.0, 28.0, 56.0], sun_color: [255.0, 178.0, 134.0],
            sun_x: 0.52, sun_y: 0.42, aurora: false, keywords: &["Places|Europe|Croatia", "Twilight"],
        },
        SceneSpec {
            title: "Rovinj Limestone Promontory",
            caption: "Crisp morning light on the Istrian coast.",
            folder_path: "2026/2026-08_Croatia", folder_name: "2026-08 Croatia",
            city: "Rovinj", country: "Croatia",
            lens: "RF 15-35mm F2.8 L IS USM", focal_mm: 24.0, aperture: 8.0, shutter: "1/500", iso: 100,
            rating: 3, pick_flag: 0, color_label: None, favorite: false,
            width: 1440, height: 1800, captured_at: 1_786_564_800_000,
            sky_top: [48.0, 118.0, 198.0], sky_bot: [228.0, 236.0, 240.0], ground: [58.0, 96.0, 104.0], sun_color: [255.0, 250.0, 224.0],
            sun_x: 0.74, sun_y: 0.22, aurora: false, keywords: &["Places|Europe|Croatia", "Architecture"],
        },
        SceneSpec {
            title: "Split Pine Coastline",
            caption: "Late afternoon sun through coastal pines.",
            folder_path: "2026/2026-08_Croatia", folder_name: "2026-08 Croatia",
            city: "Split", country: "Croatia",
            lens: "RF 28-70mm F2 L USM", focal_mm: 35.0, aperture: 2.2, shutter: "1/1000", iso: 100,
            rating: 4, pick_flag: 1, color_label: Some("Green"), favorite: false,
            width: 1800, height: 1200, captured_at: 1_786_478_400_000,
            sky_top: [54.0, 102.0, 162.0], sky_bot: [248.0, 196.0, 128.0], ground: [44.0, 74.0, 58.0], sun_color: [255.0, 232.0, 168.0],
            sun_x: 0.28, sun_y: 0.30, aurora: false, keywords: &["Places|Europe|Croatia", "Family"],
        },
        SceneSpec {
            title: "Zadar Sea Organ Horizon",
            caption: "Clean coral sunset reflection.",
            folder_path: "2026/2026-08_Croatia", folder_name: "2026-08 Croatia",
            city: "Zadar", country: "Croatia",
            lens: "RF 50mm F1.2 L USM", focal_mm: 50.0, aperture: 2.0, shutter: "1/640", iso: 200,
            rating: 4, pick_flag: 0, color_label: Some("Yellow"), favorite: true,
            width: 1920, height: 1080, captured_at: 1_786_392_000_000,
            sky_top: [68.0, 44.0, 102.0], sky_bot: [252.0, 124.0, 92.0], ground: [48.0, 36.0, 68.0], sun_color: [255.0, 206.0, 122.0],
            sun_x: 0.50, sun_y: 0.38, aurora: false, keywords: &["Places|Europe|Croatia", "Golden Hour"],
        },
        SceneSpec {
            title: "Matterhorn First Light",
            caption: "Alpenglow catching the eastern face at sunrise.",
            folder_path: "2026/2026-03_Swiss_Alps", folder_name: "2026-03 Swiss Alps",
            city: "Zermatt", country: "Switzerland",
            lens: "RF 70-200mm F2.8 L IS USM", focal_mm: 165.0, aperture: 5.6, shutter: "1/400", iso: 100,
            rating: 5, pick_flag: 1, color_label: Some("Red"), favorite: true,
            width: 1800, height: 1200, captured_at: 1_773_561_600_000,
            sky_top: [26.0, 46.0, 96.0], sky_bot: [238.0, 152.0, 162.0], ground: [48.0, 62.0, 88.0], sun_color: [255.0, 214.0, 186.0],
            sun_x: 0.72, sun_y: 0.30, aurora: false, keywords: &["Places|Europe|Switzerland", "Mountains", "Sunrise"],
        },
        SceneSpec {
            title: "Gornergrat Powder Ridge",
            caption: "High-altitude winter blue hour above the glacier.",
            folder_path: "2026/2026-03_Swiss_Alps", folder_name: "2026-03 Swiss Alps",
            city: "Zermatt", country: "Switzerland",
            lens: "RF 15-35mm F2.8 L IS USM", focal_mm: 18.0, aperture: 8.0, shutter: "1/1600", iso: 100,
            rating: 4, pick_flag: 1, color_label: Some("Blue"), favorite: false,
            width: 1200, height: 1800, captured_at: 1_773_475_200_000,
            sky_top: [16.0, 54.0, 128.0], sky_bot: [172.0, 214.0, 246.0], ground: [120.0, 146.0, 178.0], sun_color: [255.0, 252.0, 238.0],
            sun_x: 0.32, sun_y: 0.20, aurora: false, keywords: &["Places|Europe|Switzerland", "Snow", "Mountains"],
        },
        SceneSpec {
            title: "Lauterbrunnen Valley Mist",
            caption: "Morning fog drifting between steep granite walls.",
            folder_path: "2026/2026-03_Swiss_Alps", folder_name: "2026-03 Swiss Alps",
            city: "Lauterbrunnen", country: "Switzerland",
            lens: "RF 28-70mm F2 L USM", focal_mm: 42.0, aperture: 4.0, shutter: "1/320", iso: 250,
            rating: 4, pick_flag: 0, color_label: None, favorite: false,
            width: 1440, height: 1800, captured_at: 1_773_388_800_000,
            sky_top: [92.0, 118.0, 142.0], sky_bot: [212.0, 224.0, 228.0], ground: [46.0, 66.0, 62.0], sun_color: [248.0, 244.0, 226.0],
            sun_x: 0.56, sun_y: 0.26, aurora: false, keywords: &["Places|Europe|Switzerland", "Fog"],
        },
        SceneSpec {
            title: "Grindelwald Dusk Chalet",
            caption: "Cobalt dusk over fresh snowfields.",
            folder_path: "2026/2026-03_Swiss_Alps", folder_name: "2026-03 Swiss Alps",
            city: "Grindelwald", country: "Switzerland",
            lens: "RF 50mm F1.2 L USM", focal_mm: 50.0, aperture: 1.6, shutter: "1/160", iso: 800,
            rating: 5, pick_flag: 1, color_label: Some("Blue"), favorite: true,
            width: 1920, height: 1080, captured_at: 1_773_302_400_000,
            sky_top: [14.0, 26.0, 68.0], sky_bot: [78.0, 118.0, 184.0], ground: [58.0, 74.0, 108.0], sun_color: [255.0, 210.0, 136.0],
            sun_x: 0.44, sun_y: 0.36, aurora: false, keywords: &["Places|Europe|Switzerland", "Family"],
        },
        SceneSpec {
            title: "Engadin Frozen Lake",
            caption: "Crisp winter reflections under pastel clouds.",
            folder_path: "2026/2026-03_Swiss_Alps", folder_name: "2026-03 Swiss Alps",
            city: "St. Moritz", country: "Switzerland",
            lens: "RF 28-70mm F2 L USM", focal_mm: 28.0, aperture: 5.6, shutter: "1/640", iso: 100,
            rating: 3, pick_flag: 0, color_label: None, favorite: false,
            width: 1800, height: 1200, captured_at: 1_773_216_000_000,
            sky_top: [68.0, 104.0, 168.0], sky_bot: [236.0, 212.0, 206.0], ground: [132.0, 152.0, 178.0], sun_color: [255.0, 240.0, 218.0],
            sun_x: 0.65, sun_y: 0.25, aurora: false, keywords: &["Places|Europe|Switzerland", "Lake"],
        },
        SceneSpec {
            title: "Pilatus Ridge Panorama",
            caption: "Golden hour breaking over the cloud sea.",
            folder_path: "2026/2026-03_Swiss_Alps", folder_name: "2026-03 Swiss Alps",
            city: "Lucerne", country: "Switzerland",
            lens: "RF 70-200mm F2.8 L IS USM", focal_mm: 105.0, aperture: 4.0, shutter: "1/1000", iso: 125,
            rating: 4, pick_flag: 1, color_label: Some("Yellow"), favorite: false,
            width: 1920, height: 1080, captured_at: 1_773_129_600_000,
            sky_top: [42.0, 68.0, 126.0], sky_bot: [246.0, 184.0, 118.0], ground: [64.0, 72.0, 96.0], sun_color: [255.0, 230.0, 152.0],
            sun_x: 0.24, sun_y: 0.34, aurora: false, keywords: &["Places|Europe|Switzerland", "Mountains"],
        },
        SceneSpec {
            title: "Arashiyama Autumn Glow",
            caption: "Warm crimson maple foliage along the river valley.",
            folder_path: "2025/2025-11_Kyoto_Autumn", folder_name: "2025-11 Kyoto Autumn",
            city: "Kyoto", country: "Japan",
            lens: "RF 50mm F1.2 L USM", focal_mm: 50.0, aperture: 1.2, shutter: "1/500", iso: 200,
            rating: 5, pick_flag: 1, color_label: Some("Red"), favorite: true,
            width: 1200, height: 1800, captured_at: 1_763_200_800_000,
            sky_top: [74.0, 48.0, 64.0], sky_bot: [236.0, 134.0, 74.0], ground: [128.0, 38.0, 26.0], sun_color: [255.0, 214.0, 132.0],
            sun_x: 0.42, sun_y: 0.28, aurora: false, keywords: &["Places|Asia|Japan", "Autumn", "Travel"],
        },
        SceneSpec {
            title: "Kiyomizu Temple Evening",
            caption: "Lantern warmth against deep indigo hills.",
            folder_path: "2025/2025-11_Kyoto_Autumn", folder_name: "2025-11 Kyoto Autumn",
            city: "Kyoto", country: "Japan",
            lens: "RF 28-70mm F2 L USM", focal_mm: 35.0, aperture: 2.0, shutter: "1/125", iso: 1600,
            rating: 5, pick_flag: 1, color_label: Some("Red"), favorite: true,
            width: 1800, height: 1200, captured_at: 1_763_114_400_000,
            sky_top: [22.0, 24.0, 58.0], sky_bot: [188.0, 82.0, 64.0], ground: [92.0, 32.0, 24.0], sun_color: [255.0, 192.0, 96.0],
            sun_x: 0.62, sun_y: 0.38, aurora: false, keywords: &["Places|Asia|Japan", "Temples", "Night"],
        },
        SceneSpec {
            title: "Philosopher's Path Morning",
            caption: "Soft amber sunlight filtering onto canal stones.",
            folder_path: "2025/2025-11_Kyoto_Autumn", folder_name: "2025-11 Kyoto Autumn",
            city: "Kyoto", country: "Japan",
            lens: "RF 50mm F1.2 L USM", focal_mm: 50.0, aperture: 2.0, shutter: "1/320", iso: 320,
            rating: 4, pick_flag: 0, color_label: Some("Yellow"), favorite: false,
            width: 1440, height: 1800, captured_at: 1_763_028_000_000,
            sky_top: [98.0, 128.0, 154.0], sky_bot: [242.0, 206.0, 154.0], ground: [134.0, 62.0, 36.0], sun_color: [255.0, 236.0, 182.0],
            sun_x: 0.72, sun_y: 0.24, aurora: false, keywords: &["Places|Asia|Japan", "Autumn"],
        },
        SceneSpec {
            title: "Fushimi Ridge Outlook",
            caption: "Distant city haze beneath vermilion slopes.",
            folder_path: "2025/2025-11_Kyoto_Autumn", folder_name: "2025-11 Kyoto Autumn",
            city: "Kyoto", country: "Japan",
            lens: "RF 70-200mm F2.8 L IS USM", focal_mm: 85.0, aperture: 2.8, shutter: "1/640", iso: 200,
            rating: 4, pick_flag: 1, color_label: None, favorite: false,
            width: 1920, height: 1080, captured_at: 1_762_941_600_000,
            sky_top: [62.0, 76.0, 122.0], sky_bot: [244.0, 162.0, 112.0], ground: [112.0, 44.0, 32.0], sun_color: [255.0, 212.0, 148.0],
            sun_x: 0.30, sun_y: 0.34, aurora: false, keywords: &["Places|Asia|Japan", "Travel"],
        },
        SceneSpec {
            title: "Nara Cedar Clearing",
            caption: "Quiet moss greens under cool afternoon shade.",
            folder_path: "2025/2025-11_Kyoto_Autumn", folder_name: "2025-11 Kyoto Autumn",
            city: "Nara", country: "Japan",
            lens: "RF 28-70mm F2 L USM", focal_mm: 28.0, aperture: 2.8, shutter: "1/200", iso: 640,
            rating: 3, pick_flag: 0, color_label: Some("Green"), favorite: false,
            width: 1800, height: 1200, captured_at: 1_762_855_200_000,
            sky_top: [64.0, 98.0, 88.0], sky_bot: [188.0, 206.0, 174.0], ground: [42.0, 76.0, 44.0], sun_color: [246.0, 242.0, 202.0],
            sun_x: 0.48, sun_y: 0.22, aurora: false, keywords: &["Places|Asia|Japan", "Forest"],
        },
        SceneSpec {
            title: "Uji Tea Hills Dusk",
            caption: "Layered mist and warm sunset over terraced slopes.",
            folder_path: "2025/2025-11_Kyoto_Autumn", folder_name: "2025-11 Kyoto Autumn",
            city: "Uji", country: "Japan",
            lens: "RF 70-200mm F2.8 L IS USM", focal_mm: 150.0, aperture: 4.0, shutter: "1/500", iso: 400,
            rating: 4, pick_flag: 0, color_label: None, favorite: false,
            width: 1200, height: 1800, captured_at: 1_762_768_800_000,
            sky_top: [46.0, 58.0, 96.0], sky_bot: [228.0, 152.0, 108.0], ground: [54.0, 82.0, 52.0], sun_color: [255.0, 224.0, 166.0],
            sun_x: 0.60, sun_y: 0.30, aurora: false, keywords: &["Places|Asia|Japan", "Landscape"],
        },
        SceneSpec {
            title: "Kirkjufell Aurora Arc",
            caption: "Emerald northern lights ribboning above basalt peaks.",
            folder_path: "2024/2024-07_Iceland_Coast", folder_name: "2024-07 Iceland Coast",
            city: "Grundarfjörður", country: "Iceland",
            lens: "RF 15-35mm F2.8 L IS USM", focal_mm: 15.0, aperture: 2.8, shutter: "8s", iso: 3200,
            rating: 5, pick_flag: 1, color_label: Some("Green"), favorite: true,
            width: 1920, height: 1080, captured_at: 1_721_520_000_000,
            sky_top: [8.0, 18.0, 34.0], sky_bot: [18.0, 54.0, 68.0], ground: [16.0, 30.0, 42.0], sun_color: [176.0, 255.0, 214.0],
            sun_x: 0.78, sun_y: 0.18, aurora: true, keywords: &["Places|Europe|Iceland", "Aurora", "Night"],
        },
        SceneSpec {
            title: "Vík Black Sand Surf",
            caption: "Atlantic swell breaking under dramatic slate clouds.",
            folder_path: "2024/2024-07_Iceland_Coast", folder_name: "2024-07 Iceland Coast",
            city: "Vík", country: "Iceland",
            lens: "RF 28-70mm F2 L USM", focal_mm: 32.0, aperture: 5.6, shutter: "1/250", iso: 400,
            rating: 4, pick_flag: 1, color_label: None, favorite: false,
            width: 1800, height: 1200, captured_at: 1_721_433_600_000,
            sky_top: [44.0, 56.0, 72.0], sky_bot: [148.0, 166.0, 178.0], ground: [28.0, 32.0, 38.0], sun_color: [224.0, 232.0, 236.0],
            sun_x: 0.36, sun_y: 0.28, aurora: false, keywords: &["Places|Europe|Iceland", "Ocean"],
        },
        SceneSpec {
            title: "Jökulsárlón Ice Lagoon",
            caption: "Midnight sun skimming glacial icebergs.",
            folder_path: "2024/2024-07_Iceland_Coast", folder_name: "2024-07 Iceland Coast",
            city: "Höfn", country: "Iceland",
            lens: "RF 70-200mm F2.8 L IS USM", focal_mm: 90.0, aperture: 4.0, shutter: "1/400", iso: 200,
            rating: 5, pick_flag: 1, color_label: Some("Blue"), favorite: true,
            width: 1440, height: 1800, captured_at: 1_721_347_200_000,
            sky_top: [26.0, 62.0, 108.0], sky_bot: [232.0, 178.0, 146.0], ground: [58.0, 96.0, 128.0], sun_color: [255.0, 226.0, 184.0],
            sun_x: 0.50, sun_y: 0.34, aurora: false, keywords: &["Places|Europe|Iceland", "Glacier"],
        },
        SceneSpec {
            title: "Skógafoss Midnight Glow",
            caption: "Cool Nordic twilight over mossy highland cliffs.",
            folder_path: "2024/2024-07_Iceland_Coast", folder_name: "2024-07 Iceland Coast",
            city: "Skógar", country: "Iceland",
            lens: "RF 15-35mm F2.8 L IS USM", focal_mm: 20.0, aperture: 4.0, shutter: "1/60", iso: 800,
            rating: 4, pick_flag: 0, color_label: Some("Green"), favorite: false,
            width: 1200, height: 1800, captured_at: 1_721_260_800_000,
            sky_top: [18.0, 44.0, 68.0], sky_bot: [112.0, 172.0, 162.0], ground: [36.0, 74.0, 56.0], sun_color: [212.0, 246.0, 232.0],
            sun_x: 0.66, sun_y: 0.24, aurora: true, keywords: &["Places|Europe|Iceland", "Waterfall"],
        },
        SceneSpec {
            title: "Stokksnes Tidal Mirror",
            caption: "Wet volcanic sand reflecting soft rose clouds.",
            folder_path: "2024/2024-07_Iceland_Coast", folder_name: "2024-07 Iceland Coast",
            city: "Höfn", country: "Iceland",
            lens: "RF 15-35mm F2.8 L IS USM", focal_mm: 16.0, aperture: 8.0, shutter: "1/125", iso: 200,
            rating: 5, pick_flag: 1, color_label: Some("Purple"), favorite: false,
            width: 1920, height: 1080, captured_at: 1_721_174_400_000,
            sky_top: [44.0, 48.0, 92.0], sky_bot: [228.0, 148.0, 168.0], ground: [56.0, 48.0, 68.0], sun_color: [255.0, 204.0, 176.0],
            sun_x: 0.26, sun_y: 0.36, aurora: false, keywords: &["Places|Europe|Iceland", "Reflections"],
        },
        SceneSpec {
            title: "Seyðisfjörður Fjord Morning",
            caption: "Still fjord waters framed by steep snow-dusted ridges.",
            folder_path: "2024/2024-07_Iceland_Coast", folder_name: "2024-07 Iceland Coast",
            city: "Seyðisfjörður", country: "Iceland",
            lens: "RF 28-70mm F2 L USM", focal_mm: 48.0, aperture: 5.6, shutter: "1/500", iso: 100,
            rating: 3, pick_flag: 0, color_label: None, favorite: false,
            width: 1800, height: 1200, captured_at: 1_721_088_000_000,
            sky_top: [54.0, 96.0, 148.0], sky_bot: [198.0, 222.0, 232.0], ground: [44.0, 74.0, 96.0], sun_color: [252.0, 248.0, 228.0],
            sun_x: 0.58, sun_y: 0.25, aurora: false, keywords: &["Places|Europe|Iceland", "Fjord"],
        },
    ];

    for (idx, spec) in scenes.iter().enumerate() {
        let jpeg = render_scene_jpeg(spec, idx);
        let processed = pipeline.process_upload(jpeg).await.expect("process scene");
        let full_size = processed.full_bytes.len() as i64;
        let full_long_edge = processed.full_long_edge;

        let mut collections = vec![CollectionRef {
            lrc_id: "col-best".to_string(),
            name: "Best Travels".to_string(),
            is_smart: false,
        }];
        if spec.rating >= 5 {
            collections.push(CollectionRef {
                lrc_id: "col-prints".to_string(),
                name: "Print Candidates".to_string(),
                is_smart: false,
            });
        }
        if spec.favorite {
            collections.push(CollectionRef {
                lrc_id: "col-family-favs".to_string(),
                name: "LRCGallery — Family Favorites".to_string(),
                is_smart: false,
            });
        }

        let meta = IngestMetadata {
            lrc_uuid: format!("demo-uuid-{:03}", idx + 1),
            develop_hash: Some(format!("demo-dev-{:03}", idx + 1)),
            meta_hash: Some(format!("demo-meta-{:03}", idx + 1)),
            captured_at: spec.captured_at,
            rating: spec.rating,
            pick_flag: spec.pick_flag,
            color_label: spec.color_label.map(str::to_string),
            folder_path: Some(spec.folder_path.to_string()),
            folder_name: Some(spec.folder_name.to_string()),
            collections,
            keywords: spec.keywords.iter().map(|s| s.to_string()).collect(),
            camera_make: Some("Canon".to_string()),
            camera_model: Some("EOS R5".to_string()),
            lens: Some(spec.lens.to_string()),
            focal_length_mm: Some(spec.focal_mm),
            aperture: Some(spec.aperture),
            shutter_speed: Some(spec.shutter.to_string()),
            iso: Some(spec.iso),
            gps_lat: None,
            gps_lon: None,
            location_city: Some(spec.city.to_string()),
            location_country: Some(spec.country.to_string()),
            filename: format!("EOSR5_{:04}.CR3", 1001 + idx),
            title: Some(spec.title.to_string()),
            caption: Some(spec.caption.to_string()),
        };

        let db_res = writer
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
            .await
            .expect("upsert demo photo");

        write_atomic(
            &disk_path(&media_root, MediaTier::Full, db_res.photo_id, db_res.content_rev),
            &processed.full_bytes,
        )
        .expect("write full");
        write_atomic(
            &disk_path(&media_root, MediaTier::View, db_res.photo_id, db_res.content_rev),
            &processed.view_bytes,
        )
        .expect("write view");
        write_atomic(
            &disk_path(&media_root, MediaTier::Thumb, db_res.photo_id, db_res.content_rev),
            &processed.thumb_bytes,
        )
        .expect("write thumb");

        if spec.favorite {
            writer
                .update_curation(
                    db_res.photo_id,
                    CurationUpdateRequest {
                        toggle_favorite: Some(true),
                        ..Default::default()
                    },
                )
                .await
                .expect("mark favorite");
        }
    }

    println!("Seeded {} demo photos into {} and {}", scenes.len(), db_path.display(), media_root.display());
}
