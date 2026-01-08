//! Index file header and entry definitions.
//!
//! This module defines the binary structures used in index files.
//! Both [`IndexHeader`] and [`IndexEntry`] implement [`bytemuck::Pod`] for
//! zero-copy serialization.

use bytemuck::{Pod, Zeroable};

/// Magic bytes identifying an index file: "VIBEIDX\0"
pub const INDEX_MAGIC: [u8; 8] = *b"VIBEIDX\0";

/// Current index file format version.
pub const INDEX_VERSION: u32 = 1;

/// Index file header.
///
/// This header appears at the start of every index file and contains
/// metadata about the index entries that follow. The `build_id` must match
/// the corresponding pack file.
///
/// # Layout
///
/// The header is exactly 64 bytes with the following fields:
/// - `magic`: 8 bytes - "VIBEIDX\0"
/// - `version`: 4 bytes - format version (currently 1)
/// - `entry_count`: 4 bytes - number of index entries
/// - `flags`: 4 bytes - reserved flags
/// - `build_id`: 16 bytes - UUID matching the pack file
/// - `reserved`: 28 bytes - reserved for future use
///
/// # Example
///
/// ```
/// use vibe_assets::index::IndexHeader;
///
/// let build_id = [1u8; 16];
/// let header = IndexHeader::new(100, build_id);
///
/// assert!(header.validate());
/// assert_eq!(header.entry_count, 100);
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct IndexHeader {
    /// Magic bytes: "VIBEIDX\0"
    pub magic: [u8; 8],
    /// Format version number.
    pub version: u32,
    /// Number of entries in this index.
    pub entry_count: u32,
    /// Index flags (reserved for future use).
    pub flags: u32,
    /// Build identifier (UUID bytes) to match with pack files.
    pub build_id: [u8; 16],
    /// Reserved for future use.
    pub reserved: [u8; 28],
}

impl IndexHeader {
    /// Size of the index header in bytes.
    pub const SIZE: usize = 64;

    /// Create a new index header with default values.
    #[must_use]
    pub fn new(entry_count: u32, build_id: [u8; 16]) -> Self {
        Self {
            magic: INDEX_MAGIC,
            version: INDEX_VERSION,
            entry_count,
            flags: 0,
            build_id,
            reserved: [0u8; 28],
        }
    }

    /// Validate that this header has the correct magic bytes and version.
    #[must_use]
    pub fn validate(&self) -> bool {
        self.magic == INDEX_MAGIC && self.version == INDEX_VERSION
    }

    /// Check if the magic bytes are valid.
    #[must_use]
    pub fn has_valid_magic(&self) -> bool {
        self.magic == INDEX_MAGIC
    }

    /// Calculate the expected file size for the given entry count.
    #[must_use]
    pub fn expected_file_size(&self) -> usize {
        Self::SIZE + (self.entry_count as usize * IndexEntry::SIZE)
    }
}

impl Default for IndexHeader {
    fn default() -> Self {
        Self::new(0, [0u8; 16])
    }
}

/// Index entry.
///
/// Each entry maps an asset GUID to its location within a pack file.
/// Entries are sorted by GUID in the index file to enable binary search.
///
/// # Layout
///
/// The entry is exactly 56 bytes with the following fields:
/// - `guid`: 16 bytes - asset UUID
/// - `asset_type`: 2 bytes - type identifier
/// - `variant`: 2 bytes - variant index (LOD, platform, etc.)
/// - `pack_id`: 2 bytes - pack file ID (for multi-pack support)
/// - `codec`: 1 byte - compression codec
/// - `flags`: 1 byte - reserved flags
/// - `offset`: 8 bytes - byte offset in pack file
/// - `compressed_size`: 4 bytes - payload size
/// - `uncompressed_size`: 4 bytes - original size
/// - `content_hash`: 8 bytes - xxhash64 for validation
/// - `reserved`: 8 bytes - reserved for future use
///
/// # Example
///
/// ```
/// use vibe_assets::index::IndexEntry;
///
/// let guid = [1u8; 16];
/// let entry = IndexEntry::new(guid, 1, 0, 64, 500, 1000);
///
/// assert!(!entry.is_zero());
/// assert_eq!(entry.compression_ratio(), 0.5);
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct IndexEntry {
    /// Asset GUID (128-bit UUID).
    pub guid: [u8; 16],
    /// Asset type identifier.
    pub asset_type: u16,
    /// Variant index (e.g., LOD level, platform-specific).
    pub variant: u16,
    /// Pack file identifier.
    pub pack_id: u16,
    /// Compression codec used (0 = none).
    pub codec: u8,
    /// Entry flags (reserved for future use).
    pub flags: u8,
    /// Byte offset within the pack file.
    pub offset: u64,
    /// Compressed size in bytes.
    pub compressed_size: u32,
    /// Original uncompressed size in bytes.
    pub uncompressed_size: u32,
    /// Hash of the content for integrity verification.
    pub content_hash: u64,
    /// Reserved for future use.
    pub reserved: [u8; 8],
}

impl IndexEntry {
    /// Size of an index entry in bytes.
    pub const SIZE: usize = 56;

    /// Create a new index entry with the given parameters.
    #[must_use]
    pub fn new(
        guid: [u8; 16],
        asset_type: u16,
        pack_id: u16,
        offset: u64,
        compressed_size: u32,
        uncompressed_size: u32,
    ) -> Self {
        Self {
            guid,
            asset_type,
            variant: 0,
            pack_id,
            codec: 0,
            flags: 0,
            offset,
            compressed_size,
            uncompressed_size,
            content_hash: 0,
            reserved: [0u8; 8],
        }
    }

    /// Create an uncompressed entry (`compressed_size` == `uncompressed_size`).
    #[must_use]
    pub fn uncompressed(
        guid: [u8; 16],
        asset_type: u16,
        pack_id: u16,
        offset: u64,
        size: u32,
    ) -> Self {
        Self::new(guid, asset_type, pack_id, offset, size, size)
    }

    /// Check if this entry represents compressed data.
    #[must_use]
    pub fn is_compressed(&self) -> bool {
        self.codec != 0
    }

    /// Get the compression ratio (1.0 = no compression).
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn compression_ratio(&self) -> f32 {
        if self.uncompressed_size == 0 {
            1.0
        } else {
            self.compressed_size as f32 / self.uncompressed_size as f32
        }
    }

    /// Check if this is a zero/null entry.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.guid == [0u8; 16]
    }
}

impl Default for IndexEntry {
    fn default() -> Self {
        Self::new([0u8; 16], 0, 0, 0, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem;

    #[test]
    fn test_index_header_size() {
        assert_eq!(mem::size_of::<IndexHeader>(), 64);
        assert_eq!(IndexHeader::SIZE, 64);
    }

    #[test]
    fn test_index_entry_size() {
        assert_eq!(mem::size_of::<IndexEntry>(), 56);
        assert_eq!(IndexEntry::SIZE, 56);
    }

    #[test]
    fn test_index_header_new() {
        let build_id = [1u8; 16];
        let header = IndexHeader::new(100, build_id);

        assert_eq!(header.magic, INDEX_MAGIC);
        assert_eq!(header.version, INDEX_VERSION);
        assert_eq!(header.entry_count, 100);
        assert_eq!(header.build_id, build_id);
        assert!(header.validate());
    }

    #[test]
    fn test_index_header_default() {
        let header = IndexHeader::default();
        assert!(header.validate());
        assert_eq!(header.entry_count, 0);
        assert_eq!(header.build_id, [0u8; 16]);
    }

    #[test]
    fn test_index_header_validation() {
        let mut header = IndexHeader::default();
        assert!(header.validate());

        header.magic = *b"BADMAGIC";
        assert!(!header.validate());
        assert!(!header.has_valid_magic());

        header.magic = INDEX_MAGIC;
        header.version = 999;
        assert!(!header.validate());
        assert!(header.has_valid_magic());
    }

    #[test]
    fn test_index_header_expected_file_size() {
        let header = IndexHeader::new(10, [0u8; 16]);
        assert_eq!(header.expected_file_size(), 64 + 10 * 56);
    }

    #[test]
    fn test_index_entry_new() {
        let guid = [1u8; 16];
        let entry = IndexEntry::new(guid, 5, 1, 1024, 500, 1000);

        assert_eq!(entry.guid, guid);
        assert_eq!(entry.asset_type, 5);
        assert_eq!(entry.pack_id, 1);
        assert_eq!(entry.offset, 1024);
        assert_eq!(entry.compressed_size, 500);
        assert_eq!(entry.uncompressed_size, 1000);
        assert_eq!(entry.codec, 0);
    }

    #[test]
    fn test_index_entry_uncompressed() {
        let guid = [2u8; 16];
        let entry = IndexEntry::uncompressed(guid, 3, 0, 512, 2048);

        assert_eq!(entry.guid, guid);
        assert_eq!(entry.compressed_size, 2048);
        assert_eq!(entry.uncompressed_size, 2048);
        assert!(!entry.is_compressed());
    }

    #[test]
    fn test_index_entry_compressed() {
        let mut entry = IndexEntry::new([0u8; 16], 0, 0, 0, 50, 100);
        entry.codec = 1;

        assert!(entry.is_compressed());
        assert!((entry.compression_ratio() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_index_entry_is_zero() {
        let entry = IndexEntry::default();
        assert!(entry.is_zero());

        let entry = IndexEntry::new([1u8; 16], 0, 0, 0, 0, 0);
        assert!(!entry.is_zero());
    }

    #[test]
    fn test_index_header_bytemuck() {
        let header = IndexHeader::default();
        let bytes: &[u8] = bytemuck::bytes_of(&header);
        assert_eq!(bytes.len(), 64);

        let restored: &IndexHeader = bytemuck::from_bytes(bytes);
        assert_eq!(restored.magic, header.magic);
    }

    #[test]
    fn test_index_entry_bytemuck() {
        let entry = IndexEntry::default();
        let bytes: &[u8] = bytemuck::bytes_of(&entry);
        assert_eq!(bytes.len(), 56);

        let restored: &IndexEntry = bytemuck::from_bytes(bytes);
        assert_eq!(restored.guid, entry.guid);
    }

    #[test]
    fn test_compression_ratio_zero_size() {
        let entry = IndexEntry::new([0u8; 16], 0, 0, 0, 0, 0);
        assert!((entry.compression_ratio() - 1.0).abs() < f32::EPSILON);
    }
}
