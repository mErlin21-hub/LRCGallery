use std::num::NonZeroU32;
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use bytes::Bytes;
use fast_image_resize::images::Image;
use fast_image_resize::{PixelType, ResizeAlg, ResizeOptions, Resizer};
use img_parts::jpeg::Jpeg;
use img_parts::webp::WebP;
use img_parts::ImageICC;
use tokio::sync::Semaphore;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::error::AppError;

pub const VIEW_MAX_EDGE: u32 = 2048;
pub const THUMB_MAX_EDGE: u32 = 480;

#[derive(Debug)]
pub struct ProcessedMedia {
    pub width: i32,
    pub height: i32,
    pub aspect_ratio: f64,
    pub full_long_edge: i32,
    pub thumbhash: String,
    pub dominant_hex: String,
    pub full_bytes: Bytes,
    pub view_bytes: Vec<u8>,
    pub thumb_bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct MediaPipeline {
    semaphore: Arc<Semaphore>,
}

impl MediaPipeline {
    pub fn new(max_workers: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_workers.max(1))),
        }
    }

    pub async fn process_upload(&self, jpeg_bytes: Bytes) -> Result<ProcessedMedia, AppError> {
        let _permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|_| AppError::Internal("media semaphore closed".into()))?;

        tokio::task::spawn_blocking(move || process_sync(jpeg_bytes))
            .await
            .map_err(|e| AppError::Internal(format!("media worker panicked: {e}")))?
    }
}

fn process_sync(jpeg_bytes: Bytes) -> Result<ProcessedMedia, AppError> {
    if jpeg_bytes.is_empty() {
        return Err(AppError::BadRequest("empty image payload".into()));
    }

    // Extract optional ICC profile (e.g., Display P3) before decoding.
    let icc_profile = Jpeg::from_bytes(jpeg_bytes.clone())
        .ok()
        .and_then(|j| j.icc_profile());

    // Decode JPEG once in RGB8.
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(jpeg_bytes.as_ref(), options);
    let rgb = decoder
        .decode()
        .map_err(|e| AppError::Media(format!("invalid JPEG: {e:?}")))?;
    let info = decoder
        .info()
        .ok_or_else(|| AppError::Media("missing JPEG dimensions".into()))?;

    let src_w = info.width as u32;
    let src_h = info.height as u32;
    if src_w == 0 || src_h == 0 {
        return Err(AppError::Media("zero image dimensions".into()));
    }

    let full_long_edge = src_w.max(src_h) as i32;
    let aspect_ratio = (src_w as f64) / (src_h as f64);

    let src_image = Image::from_vec_u8(src_w, src_h, rgb, PixelType::U8x3)
        .map_err(|e| AppError::Media(format!("image buffer error: {e}")))?;

    let mut resizer = Resizer::new();

    // 1. View tier (<= 2048px WebP Q82, ICC preserved)
    let (view_w, view_h) = fit_long_edge(src_w, src_h, VIEW_MAX_EDGE);
    let view_rgb = resize_rgb(
        &mut resizer,
        &src_image,
        view_w,
        view_h,
        fast_image_resize::FilterType::CatmullRom,
    )?;
    let view_image = Image::from_vec_u8(view_w, view_h, view_rgb, PixelType::U8x3)
        .map_err(|e| AppError::Media(format!("view buffer error: {e}")))?;
    let mut view_bytes = encode_webp(view_image.buffer(), view_w, view_h, 82.0)?;
    if let Some(icc) = icc_profile {
        if let Ok(mut wp) = WebP::from_bytes(Bytes::from(view_bytes.clone())) {
            wp.set_icc_profile(Some(icc));
            let mut out = Vec::with_capacity(view_bytes.len() + 2048);
            if wp.encoder().write_to(&mut out).is_ok() {
                view_bytes = out;
            }
        }
    }

    // 2. Thumb tier (<= 480px WebP Q78, stripped, cascaded from 2048px view)
    let (thumb_w, thumb_h) = fit_long_edge(view_w, view_h, THUMB_MAX_EDGE);
    let thumb_rgb = resize_rgb(
        &mut resizer,
        &view_image,
        thumb_w,
        thumb_h,
        fast_image_resize::FilterType::Bilinear,
    )?;
    let thumb_image = Image::from_vec_u8(thumb_w, thumb_h, thumb_rgb, PixelType::U8x3)
        .map_err(|e| AppError::Media(format!("thumb buffer error: {e}")))?;
    let thumb_bytes = encode_webp(thumb_image.buffer(), thumb_w, thumb_h, 78.0)?;

    // 3. ThumbHash + dominant color (<= 100px, cascaded from 480px thumb)
    let (hash_w, hash_h) = fit_long_edge(thumb_w, thumb_h, 100);
    let hash_rgb = resize_rgb(
        &mut resizer,
        &thumb_image,
        hash_w,
        hash_h,
        fast_image_resize::FilterType::Bilinear,
    )?;
    let (thumbhash, dominant_hex) = compute_thumbhash_and_hex(hash_w, hash_h, &hash_rgb);

    Ok(ProcessedMedia {
        width: src_w as i32,
        height: src_h as i32,
        aspect_ratio,
        full_long_edge,
        thumbhash,
        dominant_hex,
        full_bytes: jpeg_bytes,
        view_bytes,
        thumb_bytes,
    })
}

fn fit_long_edge(w: u32, h: u32, max_edge: u32) -> (u32, u32) {
    let long = w.max(h);
    if long <= max_edge {
        return (w, h);
    }
    let scale = max_edge as f64 / long as f64;
    let nw = ((w as f64 * scale).round() as u32).max(1);
    let nh = ((h as f64 * scale).round() as u32).max(1);
    (nw, nh)
}

fn resize_rgb(
    resizer: &mut Resizer,
    src: &Image<'static>,
    dst_w: u32,
    dst_h: u32,
    filter: fast_image_resize::FilterType,
) -> Result<Vec<u8>, AppError> {
    if src.width() == dst_w && src.height() == dst_h {
        return Ok(src.buffer().to_vec());
    }
    let w_nz = NonZeroU32::new(dst_w).ok_or_else(|| AppError::Media("invalid width".into()))?;
    let h_nz = NonZeroU32::new(dst_h).ok_or_else(|| AppError::Media("invalid height".into()))?;
    let mut dst = Image::new(w_nz.get(), h_nz.get(), PixelType::U8x3);
    let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(filter));
    resizer
        .resize(src, &mut dst, &opts)
        .map_err(|e| AppError::Media(format!("resize failed: {e}")))?;
    Ok(dst.into_vec())
}

fn encode_webp(rgb: &[u8], w: u32, h: u32, quality: f32) -> Result<Vec<u8>, AppError> {
    let mut config = webp::WebPConfig::new()
        .map_err(|_| AppError::Media("failed to initialize WebPConfig".into()))?;
    config.quality = quality;
    config.method = 0; // Fastest WebP preset for rapid ingest on DS918+ Celeron J3455
    let enc = webp::Encoder::from_rgb(rgb, w, h);
    let mem = enc
        .encode_advanced(&config)
        .map_err(|e| AppError::Media(format!("WebP encode failed: {e:?}")))?;
    Ok(mem.to_vec())
}

fn compute_thumbhash_and_hex(w: u32, h: u32, rgb: &[u8]) -> (String, String) {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let mut r_sum: u64 = 0;
    let mut g_sum: u64 = 0;
    let mut b_sum: u64 = 0;
    let count = (w * h).max(1) as u64;

    for px in rgb.chunks_exact(3) {
        r_sum += px[0] as u64;
        g_sum += px[1] as u64;
        b_sum += px[2] as u64;
        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }

    let hash_bytes = thumbhash::rgba_to_thumb_hash(w as usize, h as usize, &rgba);
    let thumbhash_b64 = BASE64.encode(hash_bytes);
    let hex = format!(
        "#{:02x}{:02x}{:02x}",
        (r_sum / count) as u8,
        (g_sum / count) as u8,
        (b_sum / count) as u8
    );
    (thumbhash_b64, hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_jpeg(w: u16, h: u16) -> Bytes {
        let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
        for y in 0..h {
            for x in 0..w {
                rgb.push(((x as u32 * 255) / w.max(1) as u32) as u8);
                rgb.push(((y as u32 * 255) / h.max(1) as u32) as u8);
                rgb.push(128);
            }
        }
        let mut out = Vec::new();
        let enc = jpeg_encoder::Encoder::new(&mut out, 85);
        enc.encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        Bytes::from(out)
    }

    #[tokio::test]
    async fn pipeline_generates_verbatim_full_view_thumb_and_thumbhash() {
        let jpeg = make_test_jpeg(3000, 2000);
        let pipeline = MediaPipeline::new(2);
        let processed = pipeline.process_upload(jpeg.clone()).await.unwrap();

        assert_eq!(processed.width, 3000);
        assert_eq!(processed.height, 2000);
        assert_eq!(processed.full_long_edge, 3000);
        assert!((processed.aspect_ratio - 1.5).abs() < 1e-6);
        assert_eq!(processed.full_bytes, jpeg);

        // Verify valid WebP headers and exact dimensions
        assert_eq!(&processed.view_bytes[..4], b"RIFF");
        assert_eq!(&processed.view_bytes[8..12], b"WEBP");
        assert_eq!(&processed.thumb_bytes[..4], b"RIFF");
        assert_eq!(&processed.thumb_bytes[8..12], b"WEBP");

        let view_dec = webp::Decoder::new(&processed.view_bytes).decode().unwrap();
        assert_eq!((view_dec.width(), view_dec.height()), (2048, 1365));

        let thumb_dec = webp::Decoder::new(&processed.thumb_bytes).decode().unwrap();
        assert_eq!((thumb_dec.width(), thumb_dec.height()), (480, 320));

        assert!(!processed.thumbhash.is_empty());
        assert!(BASE64.decode(&processed.thumbhash).is_ok());
        assert_eq!(processed.dominant_hex.len(), 7);
        assert!(processed.dominant_hex.starts_with('#'));
        assert!(processed.dominant_hex[1..].chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[tokio::test]
    async fn pipeline_does_not_upscale_smaller_uploads() {
        let jpeg = make_test_jpeg(1600, 1066);
        let pipeline = MediaPipeline::new(1);
        let processed = pipeline.process_upload(jpeg).await.unwrap();
        let view_dec = webp::Decoder::new(&processed.view_bytes).decode().unwrap();
        assert_eq!((view_dec.width(), view_dec.height()), (1600, 1066));
    }
}

