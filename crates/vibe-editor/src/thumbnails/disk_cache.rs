//! The thumbnails kept on disk, so that they need not be made again in the next session.

use std::fs;
use std::io::Write;
use std::path::Path;

use super::{SourceVersion, ThumbnailCache, ThumbnailEntry, ThumbnailError, ThumbnailResult};

/// File extension for cached thumbnails.
const CACHE_EXTENSION: &str = "thumb";

impl ThumbnailCache {
    /// The kept picture of `path`, if it was made from this `version` of the file.
    ///
    /// The time of the kept file itself says nothing: the clock of a file system has steps of
    /// some milliseconds, and an image can change while its picture is being made.
    pub(super) fn load_from_disk_cache(
        &self,
        path: &Path,
        version: SourceVersion,
    ) -> Option<ThumbnailEntry> {
        Self::load_from_dir(&self.cache_dir, path, version)
    }

    /// The kept picture of `path` in the folder `dir`, if it was made from this `version`.
    pub(super) fn load_from_dir(
        dir: &Path,
        path: &Path,
        version: SourceVersion,
    ) -> Option<ThumbnailEntry> {
        let hash = Self::compute_path_hash(path)?;
        let kept = fs::read(dir.join(format!("{hash}.{CACHE_EXTENSION}"))).ok()?;
        // [version:24][width:4][height:4][rgba_data:...]
        let buffer = kept.strip_prefix(&version.to_bytes())?;
        if buffer.len() < 8 {
            return None;
        }

        let width = u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]);
        let height = u32::from_le_bytes([buffer[4], buffer[5], buffer[6], buffer[7]]);
        let expected_size = (width * height * 4) as usize + 8;

        if buffer.len() != expected_size {
            return None;
        }

        let texture_data = buffer[8..].to_vec();

        Some(ThumbnailEntry::new(
            texture_data,
            width,
            height,
            version.modified,
        ))
    }

    /// Computes a hash string for the given path (used as cache filename).
    pub(super) fn compute_path_hash(path: &Path) -> Option<String> {
        // Use a simple hash of the canonical path
        let canonical = path.canonicalize().ok()?;
        let path_str = canonical.to_string_lossy();

        // Simple FNV-1a hash
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in path_str.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }

        Some(format!("{:016x}", hash))
    }

    /// Keeps the picture that was made from a `version` of the file at `source_path`.
    pub(super) fn save_to_disk_cache(
        source_path: &Path,
        version: SourceVersion,
        picture: &ThumbnailEntry,
        cache_dir: &Path,
    ) -> ThumbnailResult<()> {
        let hash = Self::compute_path_hash(source_path).ok_or_else(|| ThumbnailError::HashError)?;

        let cache_path = cache_dir.join(format!("{hash}.{CACHE_EXTENSION}"));

        // Ensure cache directory exists
        fs::create_dir_all(cache_dir)?;

        // Write format: [version:24][width:4][height:4][rgba_data:...]
        let mut file = fs::File::create(&cache_path)?;
        file.write_all(&version.to_bytes())?;
        file.write_all(&picture.width.to_le_bytes())?;
        file.write_all(&picture.height.to_le_bytes())?;
        file.write_all(&picture.texture_data)?;

        Ok(())
    }
}
