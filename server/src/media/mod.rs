pub mod pipeline;

use std::path::{Path, PathBuf};

use crate::error::AppError;

#[derive(Debug, Clone, Copy)]
pub enum MediaTier {
    Thumb,
    View,
    Full,
}

impl MediaTier {
    pub fn dir_name(self) -> &'static str {
        match self {
            MediaTier::Thumb => "thumb",
            MediaTier::View => "view",
            MediaTier::Full => "full",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            MediaTier::Thumb | MediaTier::View => "webp",
            MediaTier::Full => "jpg",
        }
    }
}

/// Computes two-level sharded relative path: `{tier}/{shard_a}/{shard_b}/{id}_r{rev}.{ext}`
pub fn relative_path(tier: MediaTier, photo_id: i64, content_rev: i64) -> String {
    let id_u = photo_id.max(0) as u64;
    let shard_a = (id_u / 10_000) % 100;
    let shard_b = (id_u / 100) % 100;
    format!(
        "{}/{shard_a:02}/{shard_b:02}/{photo_id}_r{content_rev}.{}",
        tier.dir_name(),
        tier.ext()
    )
}

pub fn url_for(tier: MediaTier, photo_id: i64, content_rev: i64) -> String {
    format!("/media/{}", relative_path(tier, photo_id, content_rev))
}

pub fn disk_path(media_root: &Path, tier: MediaTier, photo_id: i64, content_rev: i64) -> PathBuf {
    media_root.join(relative_path(tier, photo_id, content_rev))
}

/// Writes bytes atomically via a temporary sibling file + rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::Internal("missing parent directory for media file".into()))?;
    std::fs::create_dir_all(parent)
        .map_err(|e| AppError::Internal(format!("failed to create media dir: {e}")))?;

    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("media"),
        std::process::id()
    );
    let tmp_path = parent.join(tmp_name);
    std::fs::write(&tmp_path, bytes)
        .map_err(|e| AppError::Internal(format!("failed to write temp media file: {e}")))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| AppError::Internal(format!("failed to rename temp media file: {e}")))?;
    Ok(())
}

/// Removes all three tiers for a specific `(photo_id, content_rev)` revision (ignores missing files).
pub fn delete_revision_files(media_root: &Path, photo_id: i64, content_rev: i64) {
    for tier in [MediaTier::Thumb, MediaTier::View, MediaTier::Full] {
        let p = disk_path(media_root, tier, photo_id, content_rev);
        if p.exists() {
            if let Err(err) = std::fs::remove_file(&p) {
                tracing::warn!(path = %p.display(), error = %err, "failed to remove media file");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharding_and_atomic_write_prune() {
        let dir = tempfile::tempdir().unwrap();
        let path_r1 = disk_path(dir.path(), MediaTier::Thumb, 4219, 1);
        assert!(path_r1.ends_with("thumb/00/42/4219_r1.webp"));
        assert_eq!(url_for(MediaTier::Full, 4219, 2), "/media/full/00/42/4219_r2.jpg");

        for tier in [MediaTier::Thumb, MediaTier::View, MediaTier::Full] {
            let p = disk_path(dir.path(), tier, 4219, 1);
            write_atomic(&p, b"test-bytes").unwrap();
            assert!(p.exists());
        }

        delete_revision_files(dir.path(), 4219, 1);
        for tier in [MediaTier::Thumb, MediaTier::View, MediaTier::Full] {
            assert!(!disk_path(dir.path(), tier, 4219, 1).exists());
        }
    }
}
