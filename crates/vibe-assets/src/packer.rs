//! Packer tool for generating pack + index files from asset data.
//!
//! The [`Packer`] takes asset data and generates optimized pack and index files
//! suitable for runtime loading. It handles compression, ordering for fast boot,
//! and deterministic output.
//!
//! # Examples
//!
//! Basic packing to in-memory buffers:
//!
//! ```
//! use vibe_assets::{Packer, PackerConfig, AssetGuid, AssetTypeId};
//! use std::io::Cursor;
//!
//! let packer = Packer::with_defaults();
//!
//! // Prepare some assets
//! let assets = vec![
//!     (AssetGuid::from_bytes([1u8; 16]), AssetTypeId::Texture2D, b"texture data".to_vec()),
//!     (AssetGuid::from_bytes([2u8; 16]), AssetTypeId::Mesh, b"mesh data".to_vec()),
//! ];
//!
//! // Pack to in-memory buffers
//! let pack_buffer = Cursor::new(Vec::new());
//! let index_buffer = Cursor::new(Vec::new());
//!
//! let result = packer.build(pack_buffer, index_buffer, assets)
//!     .expect("packing should succeed");
//!
//! assert_eq!(result.asset_count, 2);
//! println!("Compression ratio: {:.2}", result.compression_ratio);
//! ```
//!
//! Configuring compression and boot assets:
//!
//! ```
//! use vibe_assets::{Packer, PackerConfig, AssetGuid, AssetTypeId, CompressionCodec};
//!
//! // Configure with LZ4 compression and boot assets
//! let boot_asset = AssetGuid::from_bytes([0xFFu8; 16]);
//! let config = PackerConfig {
//!     codec: CompressionCodec::Lz4,
//!     compression_level: 5,
//!     boot_assets: vec![boot_asset],  // These will appear first in the pack
//!     platform: "windows".to_string(),
//! };
//!
//! let packer = Packer::new(config);
//! ```

use std::fs::File;
use std::io::{BufWriter, Seek, Write};
use std::path::Path;

use uuid::Uuid;

use crate::guid::AssetGuid;
use crate::index::IndexWriter;
use crate::pack::{CompressionCodec, PackError, PackWriter};
use crate::path::AssetTypeId;

/// Configuration for the asset packer.
///
/// Controls compression settings, boot asset ordering, and platform targeting.
///
/// # Examples
///
/// ```
/// use vibe_assets::{PackerConfig, CompressionCodec, AssetGuid};
///
/// // Default configuration uses Zstd compression
/// let config = PackerConfig::default();
/// assert_eq!(config.codec, CompressionCodec::Zstd);
///
/// // Custom configuration for fast decompression
/// let fast_config = PackerConfig {
///     codec: CompressionCodec::Lz4,
///     compression_level: 1,
///     boot_assets: vec![AssetGuid::from_bytes([1u8; 16])],
///     platform: "mobile".to_string(),
/// };
/// ```
#[derive(Debug, Clone)]
pub struct PackerConfig {
    /// Compression codec to use.
    pub codec: CompressionCodec,
    /// Compression level (codec-dependent).
    pub compression_level: i32,
    /// GUIDs of boot assets that should appear first in pack.
    pub boot_assets: Vec<AssetGuid>,
    /// Target platform name (for output path).
    pub platform: String,
}

impl Default for PackerConfig {
    fn default() -> Self {
        Self {
            codec: CompressionCodec::Zstd,
            compression_level: 3,
            boot_assets: Vec::new(),
            platform: "default".to_string(),
        }
    }
}

/// Result of a pack operation containing statistics.
#[derive(Debug, Clone)]
pub struct PackResult {
    /// Number of assets packed.
    pub asset_count: u32,
    /// Total size of pack file in bytes.
    pub pack_size: u64,
    /// Total size of index file in bytes.
    pub index_size: u64,
    /// Total uncompressed size of all assets.
    pub uncompressed_size: u64,
    /// Overall compression ratio (`pack_size` / `uncompressed_size`).
    pub compression_ratio: f32,
    /// Build ID used for this pack.
    pub build_id: [u8; 16],
}

/// Asset packer that generates pack + index files from asset data.
///
/// The packer handles:
/// - Compression using the configured codec
/// - Deterministic asset ordering (boot assets first, then sorted by GUID)
/// - Generation of matching pack and index files with the same build ID
///
/// # Examples
///
/// ```
/// use vibe_assets::{Packer, AssetGuid, AssetTypeId};
/// use std::io::Cursor;
///
/// let packer = Packer::with_defaults();
///
/// let assets = vec![
///     (AssetGuid::from_bytes([1u8; 16]), AssetTypeId::Texture2D, b"data".to_vec()),
/// ];
///
/// let result = packer.build(
///     Cursor::new(Vec::new()),
///     Cursor::new(Vec::new()),
///     assets,
/// ).expect("should pack successfully");
///
/// assert_eq!(result.asset_count, 1);
/// ```
pub struct Packer {
    config: PackerConfig,
}

impl Packer {
    /// Create a new packer with the given config.
    #[must_use]
    pub fn new(config: PackerConfig) -> Self {
        Self { config }
    }

    /// Create with default config.
    #[must_use]
    pub fn with_defaults() -> Self {
        Self::new(PackerConfig::default())
    }

    /// Build a pack from asset data.
    ///
    /// Takes an iterator of (`AssetGuid`, `AssetTypeId`, data) tuples and writes
    /// the pack and index files to the provided writers.
    ///
    /// # Arguments
    ///
    /// * `pack_writer` - Writer for the pack file output.
    /// * `index_writer` - Writer for the index file output.
    /// * `assets` - Iterator of (GUID, type, data) tuples.
    ///
    /// # Returns
    ///
    /// Statistics about the pack operation.
    ///
    /// # Errors
    ///
    /// Returns an error if compression or writing fails.
    pub fn build<W: Write + Seek>(
        &self,
        pack_writer: W,
        index_writer: W,
        assets: impl IntoIterator<Item = (AssetGuid, AssetTypeId, Vec<u8>)>,
    ) -> Result<PackResult, PackError> {
        // Generate unique build_id using UUID v4
        let build_id = *Uuid::new_v4().as_bytes();

        // Collect assets for ordering
        let assets: Vec<_> = assets.into_iter().collect();

        // Order assets: boot assets first, then sorted by GUID
        let ordered_assets = self.order_assets(assets);

        // Create writers with matching build_id
        let mut pack = PackWriter::new(pack_writer, build_id)?;
        let mut index = IndexWriter::new(build_id);

        // Track statistics
        let mut uncompressed_size: u64 = 0;

        // Process each asset
        for (guid, asset_type, data) in ordered_assets {
            let data_len = data.len();
            uncompressed_size += data_len as u64;

            // Compress and write chunk to pack
            let compressed = self
                .config
                .codec
                .compress_with_level(&data, self.config.compression_level)?;
            #[allow(clippy::cast_possible_truncation)]
            let payload_size = compressed.len() as u32;

            // Write chunk (chunk_type 0 = asset data)
            let offset = pack.write_chunk(0, &data, self.config.codec)?;

            // Add entry to index
            #[allow(clippy::cast_possible_truncation)]
            let data_len_u32 = data_len as u32;
            index.add(
                guid,
                asset_type,
                offset,
                payload_size,
                data_len_u32,
                self.config.codec,
            );
        }

        // Write index and get hash
        let mut index_buffer = Vec::new();
        let index_hash = index.write(&mut index_buffer)?;

        // Write index to the provided writer
        let mut index_out = index_writer;
        index_out.write_all(&index_buffer)?;
        let index_size = index_buffer.len() as u64;

        // Finalize pack with index hash
        let pack_size = pack.current_offset();
        let asset_count = pack.chunks_written();
        pack.finalize(index_hash)?;

        // Calculate compression ratio
        #[allow(clippy::cast_precision_loss)]
        let compression_ratio = if uncompressed_size > 0 {
            pack_size as f32 / uncompressed_size as f32
        } else {
            1.0
        };

        Ok(PackResult {
            asset_count,
            pack_size,
            index_size,
            uncompressed_size,
            compression_ratio,
            build_id,
        })
    }

    /// Build to file paths (convenience).
    ///
    /// # Arguments
    ///
    /// * `pack_path` - Path for the pack file output.
    /// * `index_path` - Path for the index file output.
    /// * `assets` - Iterator of (GUID, type, data) tuples.
    ///
    /// # Returns
    ///
    /// Statistics about the pack operation.
    ///
    /// # Errors
    ///
    /// Returns an error if file creation, compression, or writing fails.
    pub fn build_to_files(
        &self,
        pack_path: &Path,
        index_path: &Path,
        assets: impl IntoIterator<Item = (AssetGuid, AssetTypeId, Vec<u8>)>,
    ) -> Result<PackResult, PackError> {
        let pack_file = File::create(pack_path)?;
        let index_file = File::create(index_path)?;

        let pack_writer = BufWriter::new(pack_file);
        let index_writer = BufWriter::new(index_file);

        self.build(pack_writer, index_writer, assets)
    }

    /// Order assets: boot assets first (in config order), then remaining sorted by GUID.
    fn order_assets(
        &self,
        assets: Vec<(AssetGuid, AssetTypeId, Vec<u8>)>,
    ) -> Vec<(AssetGuid, AssetTypeId, Vec<u8>)> {
        // Create a set of boot asset GUIDs for fast lookup
        let boot_set: std::collections::HashSet<_> = self.config.boot_assets.iter().collect();

        // Separate boot assets from regular assets
        let mut boot_assets: Vec<_> = Vec::new();
        let mut regular_assets: Vec<_> = Vec::new();

        for asset in assets {
            if boot_set.contains(&asset.0) {
                boot_assets.push(asset);
            } else {
                regular_assets.push(asset);
            }
        }

        // Sort boot assets by their position in the config list
        boot_assets.sort_by_key(|(guid, _, _)| {
            self.config
                .boot_assets
                .iter()
                .position(|g| g == guid)
                .unwrap_or(usize::MAX)
        });

        // Sort remaining assets by GUID (lexicographic byte order)
        regular_assets.sort_by(|(a, _, _), (b, _, _)| a.cmp(b));

        // Combine: boot assets first, then sorted regular assets
        let mut result = boot_assets;
        result.extend(regular_assets);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Helper to create a seekable in-memory buffer
    fn memory_buffer() -> Cursor<Vec<u8>> {
        Cursor::new(Vec::new())
    }

    #[test]
    fn test_packer_with_default_config() {
        let packer = Packer::with_defaults();
        assert_eq!(packer.config.codec, CompressionCodec::Zstd);
        assert_eq!(packer.config.compression_level, 3);
        assert!(packer.config.boot_assets.is_empty());
        assert_eq!(packer.config.platform, "default");
    }

    #[test]
    fn test_packer_custom_config() {
        let config = PackerConfig {
            codec: CompressionCodec::Lz4,
            compression_level: 5,
            boot_assets: vec![AssetGuid::from_bytes([1u8; 16])],
            platform: "windows".to_string(),
        };
        let packer = Packer::new(config);
        assert_eq!(packer.config.codec, CompressionCodec::Lz4);
        assert_eq!(packer.config.compression_level, 5);
        assert_eq!(packer.config.boot_assets.len(), 1);
        assert_eq!(packer.config.platform, "windows");
    }

    #[test]
    fn test_packer_empty_pack() {
        let packer = Packer::with_defaults();

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, std::iter::empty())
            .expect("should build empty pack");

        assert_eq!(result.asset_count, 0);
        assert_eq!(result.uncompressed_size, 0);
        assert!((result.compression_ratio - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_packer_single_asset() {
        let packer = Packer::with_defaults();

        let guid = AssetGuid::from_bytes([1u8; 16]);
        let data = b"hello world asset data".to_vec();
        let data_len = data.len() as u64;

        let assets = vec![(guid, AssetTypeId::Texture2D, data)];

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, assets)
            .expect("should build single asset pack");

        assert_eq!(result.asset_count, 1);
        assert_eq!(result.uncompressed_size, data_len);
        assert!(result.pack_size > 0);
        assert!(result.index_size > 0);
    }

    #[test]
    fn test_packer_multiple_assets_sorted() {
        let packer = Packer::with_defaults();

        // Create assets with GUIDs in reverse order
        let guid3 = AssetGuid::from_bytes([3u8; 16]);
        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);

        let assets = vec![
            (guid3, AssetTypeId::Mesh, b"mesh data".to_vec()),
            (guid1, AssetTypeId::Texture2D, b"texture data".to_vec()),
            (guid2, AssetTypeId::Audio, b"audio data".to_vec()),
        ];

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, assets)
            .expect("should build pack");

        assert_eq!(result.asset_count, 3);
    }

    #[test]
    fn test_packer_boot_assets_first() {
        // Create GUIDs
        let boot_guid = AssetGuid::from_bytes([0xFFu8; 16]); // Would normally sort last
        let regular_guid = AssetGuid::from_bytes([0x00u8; 16]); // Would normally sort first

        let config = PackerConfig {
            boot_assets: vec![boot_guid],
            ..Default::default()
        };
        let packer = Packer::new(config);

        let assets = vec![
            (regular_guid, AssetTypeId::Mesh, b"regular".to_vec()),
            (boot_guid, AssetTypeId::Texture2D, b"boot".to_vec()),
        ];

        // Test ordering
        let ordered = packer.order_assets(assets);

        // Boot asset should be first even though its GUID would sort last
        assert_eq!(ordered[0].0, boot_guid);
        assert_eq!(ordered[1].0, regular_guid);
    }

    #[test]
    fn test_packer_boot_assets_preserve_order() {
        // Create boot assets that should maintain their config order
        let boot1 = AssetGuid::from_bytes([0xBBu8; 16]);
        let boot2 = AssetGuid::from_bytes([0xAAu8; 16]); // Would sort before boot1

        let config = PackerConfig {
            boot_assets: vec![boot1, boot2], // boot1 should come first despite GUID
            ..Default::default()
        };
        let packer = Packer::new(config);

        let assets = vec![
            (boot2, AssetTypeId::Mesh, b"boot2".to_vec()),
            (boot1, AssetTypeId::Texture2D, b"boot1".to_vec()),
        ];

        let ordered = packer.order_assets(assets);

        // Should preserve config order, not GUID order
        assert_eq!(ordered[0].0, boot1);
        assert_eq!(ordered[1].0, boot2);
    }

    #[test]
    fn test_packer_deterministic_output() {
        // Same input should produce same output (except build_id)
        let assets1 = vec![
            (
                AssetGuid::from_bytes([1u8; 16]),
                AssetTypeId::Texture2D,
                b"texture".to_vec(),
            ),
            (
                AssetGuid::from_bytes([2u8; 16]),
                AssetTypeId::Mesh,
                b"mesh".to_vec(),
            ),
        ];

        let assets2 = vec![
            (
                AssetGuid::from_bytes([1u8; 16]),
                AssetTypeId::Texture2D,
                b"texture".to_vec(),
            ),
            (
                AssetGuid::from_bytes([2u8; 16]),
                AssetTypeId::Mesh,
                b"mesh".to_vec(),
            ),
        ];

        let packer = Packer::with_defaults();

        let pack1 = memory_buffer();
        let index1 = memory_buffer();
        let result1 = packer
            .build(pack1, index1, assets1)
            .expect("should build pack 1");

        let pack2 = memory_buffer();
        let index2 = memory_buffer();
        let result2 = packer
            .build(pack2, index2, assets2)
            .expect("should build pack 2");

        // Same counts and sizes (build_id will differ)
        assert_eq!(result1.asset_count, result2.asset_count);
        assert_eq!(result1.pack_size, result2.pack_size);
        assert_eq!(result1.index_size, result2.index_size);
        assert_eq!(result1.uncompressed_size, result2.uncompressed_size);
    }

    #[test]
    fn test_packer_compression_none() {
        let config = PackerConfig {
            codec: CompressionCodec::None,
            ..Default::default()
        };
        let packer = Packer::new(config);

        let data = vec![b'x'; 1000];
        let assets = vec![(AssetGuid::from_bytes([1u8; 16]), AssetTypeId::Mesh, data)];

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, assets)
            .expect("should build pack");

        assert_eq!(result.asset_count, 1);
        // With no compression, pack should be larger than data (includes headers)
        assert!(result.pack_size >= 1000);
    }

    #[test]
    fn test_packer_compression_zstd() {
        let config = PackerConfig {
            codec: CompressionCodec::Zstd,
            compression_level: 3,
            ..Default::default()
        };
        let packer = Packer::new(config);

        // Highly compressible data
        let data = vec![b'a'; 10000];
        let assets = vec![(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Texture2D,
            data,
        )];

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, assets)
            .expect("should build pack");

        // Compression ratio should be good for repetitive data
        assert!(
            result.compression_ratio < 0.5,
            "Expected good compression ratio, got {}",
            result.compression_ratio
        );
    }

    #[test]
    fn test_packer_compression_lz4() {
        let config = PackerConfig {
            codec: CompressionCodec::Lz4,
            ..Default::default()
        };
        let packer = Packer::new(config);

        // Highly compressible data
        let data = vec![b'b'; 10000];
        let assets = vec![(AssetGuid::from_bytes([1u8; 16]), AssetTypeId::Audio, data)];

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, assets)
            .expect("should build pack");

        assert_eq!(result.asset_count, 1);
        // LZ4 should also compress well
        assert!(
            result.compression_ratio < 0.5,
            "Expected good compression ratio, got {}",
            result.compression_ratio
        );
    }

    #[test]
    fn test_pack_result_statistics() {
        let packer = Packer::with_defaults();

        let data1 = vec![b'x'; 500];
        let data2 = vec![b'y'; 300];
        let total_uncompressed = 800u64;

        let assets = vec![
            (
                AssetGuid::from_bytes([1u8; 16]),
                AssetTypeId::Texture2D,
                data1,
            ),
            (AssetGuid::from_bytes([2u8; 16]), AssetTypeId::Mesh, data2),
        ];

        let pack_buffer = memory_buffer();
        let index_buffer = memory_buffer();

        let result = packer
            .build(pack_buffer, index_buffer, assets)
            .expect("should build pack");

        assert_eq!(result.asset_count, 2);
        assert_eq!(result.uncompressed_size, total_uncompressed);
        assert!(result.pack_size > 0);
        assert!(result.index_size > 0);
        assert!(result.build_id != [0u8; 16]);
    }

    #[test]
    fn test_packer_build_id_unique() {
        let packer = Packer::with_defaults();

        let assets1 = vec![(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Mesh,
            b"data".to_vec(),
        )];
        let assets2 = vec![(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Mesh,
            b"data".to_vec(),
        )];

        let pack1 = memory_buffer();
        let index1 = memory_buffer();
        let result1 = packer
            .build(pack1, index1, assets1)
            .expect("should build pack 1");

        let pack2 = memory_buffer();
        let index2 = memory_buffer();
        let result2 = packer
            .build(pack2, index2, assets2)
            .expect("should build pack 2");

        // Each build should have a unique build_id
        assert_ne!(result1.build_id, result2.build_id);
    }

    #[test]
    fn test_order_assets_mixed() {
        let boot1 = AssetGuid::from_bytes([0x50u8; 16]);
        let boot2 = AssetGuid::from_bytes([0x40u8; 16]);
        let regular1 = AssetGuid::from_bytes([0x30u8; 16]);
        let regular2 = AssetGuid::from_bytes([0x20u8; 16]);
        let regular3 = AssetGuid::from_bytes([0x10u8; 16]);

        let config = PackerConfig {
            boot_assets: vec![boot1, boot2],
            ..Default::default()
        };
        let packer = Packer::new(config);

        let assets = vec![
            (regular2, AssetTypeId::Mesh, b"r2".to_vec()),
            (boot2, AssetTypeId::Texture2D, b"b2".to_vec()),
            (regular3, AssetTypeId::Audio, b"r3".to_vec()),
            (regular1, AssetTypeId::Material, b"r1".to_vec()),
            (boot1, AssetTypeId::Scene, b"b1".to_vec()),
        ];

        let ordered = packer.order_assets(assets);

        // Boot assets first in config order
        assert_eq!(ordered[0].0, boot1);
        assert_eq!(ordered[1].0, boot2);

        // Regular assets sorted by GUID
        assert_eq!(ordered[2].0, regular3); // 0x10
        assert_eq!(ordered[3].0, regular2); // 0x20
        assert_eq!(ordered[4].0, regular1); // 0x30
    }
}
