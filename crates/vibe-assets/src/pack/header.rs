//! Pack and chunk header definitions.
//!
//! This module defines the binary header structures used in pack files.
//! Both [`PackHeader`] and [`ChunkHeader`] implement [`bytemuck::Pod`] for
//! zero-copy serialization.

use bytemuck::{Pod, Zeroable};

/// Magic bytes identifying a pack file: "VIBEPACK"
pub const PACK_MAGIC: [u8; 8] = *b"VIBEPACK";

/// Current pack file format version.
pub const PACK_VERSION: u32 = 1;

/// Default alignment for data within pack files (64 bytes for cache efficiency).
pub const DEFAULT_ALIGNMENT: u32 = 64;

/// Magic bytes identifying a chunk: "CHNK"
pub const CHUNK_MAGIC: [u8; 4] = *b"CHNK";

/// Current chunk format version.
pub const CHUNK_VERSION: u16 = 1;

/// Pack file header.
///
/// This header appears at the start of every pack file and contains
/// metadata about the pack contents. It includes a build ID for matching
/// with index files and a hash for validating index integrity.
///
/// # Layout
///
/// The header is exactly 64 bytes with the following fields:
/// - `magic`: 8 bytes - "VIBEPACK"
/// - `version`: 4 bytes - format version (currently 1)
/// - `header_size`: 4 bytes - size of this header
/// - `flags`: 4 bytes - reserved flags
/// - `default_alignment`: 4 bytes - chunk alignment (default 64)
/// - `build_id`: 16 bytes - UUID matching the index
/// - `index_hash`: 8 bytes - xxhash64 of index data
/// - `reserved`: 16 bytes - reserved for future use
///
/// # Example
///
/// ```
/// use vibe_assets::pack::PackHeader;
///
/// let build_id = [1u8; 16];
/// let header = PackHeader::new(build_id);
///
/// assert!(header.validate());
/// assert_eq!(header.build_id, build_id);
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PackHeader {
    /// Magic bytes: "VIBEPACK"
    pub magic: [u8; 8],
    /// Format version number.
    pub version: u32,
    /// Size of this header in bytes.
    pub header_size: u32,
    /// Pack flags (reserved for future use).
    pub flags: u32,
    /// Default alignment for chunks in this pack.
    pub default_alignment: u32,
    /// Build identifier (UUID bytes) to match with index files.
    pub build_id: [u8; 16],
    /// Hash of the associated index data for validation.
    pub index_hash: u64,
    /// Reserved for future use.
    pub reserved: [u8; 16],
}

impl PackHeader {
    /// Size of the pack header in bytes.
    pub const SIZE: usize = 64;

    /// Create a new pack header with default values.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn new(build_id: [u8; 16]) -> Self {
        Self {
            magic: PACK_MAGIC,
            version: PACK_VERSION,
            header_size: Self::SIZE as u32,
            flags: 0,
            default_alignment: DEFAULT_ALIGNMENT,
            build_id,
            index_hash: 0,
            reserved: [0u8; 16],
        }
    }

    /// Validate that this header has the correct magic bytes and version.
    #[must_use]
    pub fn validate(&self) -> bool {
        self.magic == PACK_MAGIC && self.version == PACK_VERSION
    }

    /// Check if the magic bytes are valid.
    #[must_use]
    pub fn has_valid_magic(&self) -> bool {
        self.magic == PACK_MAGIC
    }
}

impl Default for PackHeader {
    fn default() -> Self {
        Self::new([0u8; 16])
    }
}

/// Chunk header.
///
/// Each chunk in a pack file is preceded by this header, which describes
/// the chunk's type, compression, and size. The header enables random access
/// and validation of individual chunks.
///
/// # Layout
///
/// The header is exactly 32 bytes with the following fields:
/// - `magic`: 4 bytes - "CHNK"
/// - `chunk_version`: 2 bytes - format version
/// - `chunk_type`: 2 bytes - application-defined type ID
/// - `codec`: 1 byte - compression codec (0=none, 1=zstd, 2=lz4)
/// - `flags`: 1 byte - reserved flags
/// - `header_size`: 2 bytes - size of this header
/// - `payload_size`: 4 bytes - compressed size
/// - `uncompressed_size`: 4 bytes - original size
/// - `_padding`: 4 bytes - alignment padding
/// - `content_hash`: 8 bytes - xxhash64 of uncompressed data
///
/// # Example
///
/// ```
/// use vibe_assets::pack::ChunkHeader;
///
/// // Create an uncompressed chunk header
/// let header = ChunkHeader::uncompressed(1, 1024);
/// assert!(!header.is_compressed());
/// assert_eq!(header.payload_size, header.uncompressed_size);
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ChunkHeader {
    /// Magic bytes: "CHNK"
    pub magic: [u8; 4],
    /// Chunk format version.
    pub chunk_version: u16,
    /// Type identifier for the chunk contents.
    pub chunk_type: u16,
    /// Compression codec used (0 = none).
    pub codec: u8,
    /// Chunk flags (reserved for future use).
    pub flags: u8,
    /// Size of this header in bytes.
    pub header_size: u16,
    /// Size of the payload (compressed if codec != 0).
    pub payload_size: u32,
    /// Original uncompressed size of the data.
    pub uncompressed_size: u32,
    /// Padding for 8-byte alignment of `content_hash`.
    #[allow(clippy::pub_underscore_fields)]
    pub _padding: [u8; 4],
    /// Hash of the content for integrity verification.
    pub content_hash: u64,
}

impl ChunkHeader {
    /// Size of the chunk header in bytes.
    pub const SIZE: usize = 32;

    /// Create a new chunk header with default values.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn new(chunk_type: u16, payload_size: u32, uncompressed_size: u32) -> Self {
        Self {
            magic: CHUNK_MAGIC,
            chunk_version: CHUNK_VERSION,
            chunk_type,
            codec: 0,
            flags: 0,
            header_size: Self::SIZE as u16,
            payload_size,
            uncompressed_size,
            _padding: [0u8; 4],
            content_hash: 0,
        }
    }

    /// Create a new uncompressed chunk header.
    #[must_use]
    pub fn uncompressed(chunk_type: u16, size: u32) -> Self {
        Self::new(chunk_type, size, size)
    }

    /// Validate that this header has the correct magic bytes and version.
    #[must_use]
    pub fn validate(&self) -> bool {
        self.magic == CHUNK_MAGIC && self.chunk_version == CHUNK_VERSION
    }

    /// Check if the magic bytes are valid.
    #[must_use]
    pub fn has_valid_magic(&self) -> bool {
        self.magic == CHUNK_MAGIC
    }

    /// Check if this chunk is compressed.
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
            self.payload_size as f32 / self.uncompressed_size as f32
        }
    }
}

impl Default for ChunkHeader {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem;

    #[test]
    fn test_pack_header_size() {
        assert_eq!(mem::size_of::<PackHeader>(), 64);
        assert_eq!(PackHeader::SIZE, 64);
    }

    #[test]
    fn test_chunk_header_size() {
        assert_eq!(mem::size_of::<ChunkHeader>(), 32);
        assert_eq!(ChunkHeader::SIZE, 32);
    }

    #[test]
    fn test_pack_header_new() {
        let build_id = [1u8; 16];
        let header = PackHeader::new(build_id);

        assert_eq!(header.magic, PACK_MAGIC);
        assert_eq!(header.version, PACK_VERSION);
        assert_eq!(header.header_size, 64);
        assert_eq!(header.default_alignment, DEFAULT_ALIGNMENT);
        assert_eq!(header.build_id, build_id);
        assert!(header.validate());
    }

    #[test]
    fn test_pack_header_default() {
        let header = PackHeader::default();
        assert!(header.validate());
        assert_eq!(header.build_id, [0u8; 16]);
    }

    #[test]
    fn test_pack_header_validation() {
        let mut header = PackHeader::default();
        assert!(header.validate());

        header.magic = *b"BADMAGIC";
        assert!(!header.validate());
        assert!(!header.has_valid_magic());

        header.magic = PACK_MAGIC;
        header.version = 999;
        assert!(!header.validate());
        assert!(header.has_valid_magic());
    }

    #[test]
    fn test_chunk_header_new() {
        let header = ChunkHeader::new(1, 100, 200);

        assert_eq!(header.magic, CHUNK_MAGIC);
        assert_eq!(header.chunk_version, CHUNK_VERSION);
        assert_eq!(header.chunk_type, 1);
        assert_eq!(header.payload_size, 100);
        assert_eq!(header.uncompressed_size, 200);
        assert!(header.validate());
    }

    #[test]
    fn test_chunk_header_uncompressed() {
        let header = ChunkHeader::uncompressed(5, 1024);

        assert_eq!(header.chunk_type, 5);
        assert_eq!(header.payload_size, 1024);
        assert_eq!(header.uncompressed_size, 1024);
        assert_eq!(header.codec, 0);
        assert!(!header.is_compressed());
    }

    #[test]
    fn test_chunk_header_compressed() {
        let mut header = ChunkHeader::new(1, 50, 100);
        header.codec = 1; // Some compression codec

        assert!(header.is_compressed());
        assert!((header.compression_ratio() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn test_chunk_header_validation() {
        let mut header = ChunkHeader::default();
        assert!(header.validate());

        header.magic = *b"BAD!";
        assert!(!header.validate());
        assert!(!header.has_valid_magic());
    }

    #[test]
    fn test_pack_header_bytemuck() {
        let header = PackHeader::default();
        let bytes: &[u8] = bytemuck::bytes_of(&header);
        assert_eq!(bytes.len(), 64);

        let restored: &PackHeader = bytemuck::from_bytes(bytes);
        assert_eq!(restored.magic, header.magic);
    }

    #[test]
    fn test_chunk_header_bytemuck() {
        let header = ChunkHeader::default();
        let bytes: &[u8] = bytemuck::bytes_of(&header);
        assert_eq!(bytes.len(), 32);

        let restored: &ChunkHeader = bytemuck::from_bytes(bytes);
        assert_eq!(restored.magic, header.magic);
    }

    #[test]
    fn test_compression_ratio_zero_size() {
        let header = ChunkHeader::new(0, 0, 0);
        assert!((header.compression_ratio() - 1.0).abs() < f32::EPSILON);
    }
}
