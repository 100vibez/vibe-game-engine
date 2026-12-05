//! The thumbnails kept on disk, so that they need not be made again in the next session.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{ThumbnailCache, ThumbnailEntry, ThumbnailError, ThumbnailResult};

/// File extension for cached thumbnails.
const CACHE_EXTENSION: &str = "thumb";

impl ThumbnailCache {
    /// Attempts to load a thumbnail from the disk cache.
    pub(super) fn load_from_disk_cache(
        &self,
        path: &Path,
        source_modified: SystemTime,
    ) -> Option<ThumbnailEntry> {
        let cache_path = self.cache_path_for(path)?;

        if !cache_path.exists() {
            return None;
        }

        // Check if cache file is newer than source
        let cache_modified = fs::metadata(&cache_path).and_then(|m| m.modified()).ok()?;

        if cache_modified < source_modified {
            // Cache is stale
            return None;
        }

        // Load cached thumbnail
        let mut file = fs::File::open(&cache_path).ok()?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer).ok()?;

        // Parse cached data: [width:4][height:4][rgba_data:...]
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
            source_modified,
        ))
    }

    /// Returns the cache file path for a given source file.
    fn cache_path_for(&self, path: &Path) -> Option<PathBuf> {
        let hash = Self::compute_path_hash(path)?;
        Some(self.cache_dir.join(format!("{hash}.{CACHE_EXTENSION}")))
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

    /// Saves a thumbnail to the disk cache.
    pub(super) fn save_to_disk_cache(
        source_path: &Path,
        texture_data: &[u8],
        width: u32,
        height: u32,
        cache_dir: &Path,
    ) -> ThumbnailResult<()> {
        let hash = Self::compute_path_hash(source_path).ok_or_else(|| ThumbnailError::HashError)?;

        let cache_path = cache_dir.join(format!("{hash}.{CACHE_EXTENSION}"));

        // Ensure cache directory exists
        fs::create_dir_all(cache_dir)?;

        // Write format: [width:4][height:4][rgba_data:...]
        let mut file = fs::File::create(&cache_path)?;
        file.write_all(&width.to_le_bytes())?;
        file.write_all(&height.to_le_bytes())?;
        file.write_all(texture_data)?;

        Ok(())
    }
}
