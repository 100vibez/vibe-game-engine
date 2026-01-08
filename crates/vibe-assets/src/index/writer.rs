//! Index file writer for generating asset index files.
//!
//! This module provides the [`IndexWriter`] struct for creating index files
//! that map asset GUIDs to their locations within pack files.

use bytemuck::bytes_of;
use std::io::Write;
use xxhash_rust::xxh64::xxh64;

use crate::pack::{CompressionCodec, PackError};
use crate::path::AssetTypeId;
use crate::AssetGuid;

use super::{IndexEntry, IndexHeader};

/// Writer for creating index files that map GUIDs to pack offsets.
///
/// The `IndexWriter` collects index entries and writes them to an index file.
/// Entries are sorted by GUID before writing to enable efficient binary search
/// during asset lookup.
///
/// # Example
///
/// ```
/// use std::io::Cursor;
/// use vibe_assets::index::IndexWriter;
/// use vibe_assets::AssetGuid;
/// use vibe_assets::AssetTypeId;
/// use vibe_assets::pack::CompressionCodec;
///
/// let build_id = [1u8; 16];
/// let mut writer = IndexWriter::new(build_id);
///
/// // Add entries for assets in the pack file
/// let guid1 = AssetGuid::from_bytes([1u8; 16]);
/// let guid2 = AssetGuid::from_bytes([2u8; 16]);
///
/// writer.add(guid1, AssetTypeId::Texture2D, 64, 1000, 2000, CompressionCodec::Zstd);
/// writer.add(guid2, AssetTypeId::Mesh, 1064, 500, 500, CompressionCodec::None);
///
/// assert_eq!(writer.len(), 2);
///
/// // Write the index and get the hash for the pack header
/// let mut buffer = Cursor::new(Vec::new());
/// let hash = writer.write(&mut buffer).unwrap();
///
/// // The hash should be stored in the pack file's header
/// assert_ne!(hash, 0);
/// ```
pub struct IndexWriter {
    build_id: [u8; 16],
    entries: Vec<IndexEntry>,
}

impl IndexWriter {
    /// Create a new index writer with matching build ID.
    ///
    /// The build ID should match the pack file that this index references.
    #[must_use]
    pub fn new(build_id: [u8; 16]) -> Self {
        Self {
            build_id,
            entries: Vec::new(),
        }
    }

    /// Add an entry mapping GUID to pack location.
    ///
    /// # Arguments
    ///
    /// * `entry` - The index entry to add.
    pub fn add_entry(&mut self, entry: IndexEntry) {
        self.entries.push(entry);
    }

    /// Add an entry with parameters.
    ///
    /// This is a convenience method that creates an `IndexEntry` and adds it.
    ///
    /// # Arguments
    ///
    /// * `guid` - The asset's unique identifier.
    /// * `asset_type` - The type of asset.
    /// * `pack_offset` - Byte offset within the pack file.
    /// * `payload_size` - Compressed size in bytes.
    /// * `uncompressed_size` - Original uncompressed size in bytes.
    /// * `codec` - The compression codec used.
    pub fn add(
        &mut self,
        guid: AssetGuid,
        asset_type: AssetTypeId,
        pack_offset: u64,
        payload_size: u32,
        uncompressed_size: u32,
        codec: CompressionCodec,
    ) {
        let mut entry = IndexEntry::new(
            *guid.as_bytes(),
            asset_type.to_u16(),
            0, // pack_id - we only support single pack files for now
            pack_offset,
            payload_size,
            uncompressed_size,
        );
        entry.codec = codec.as_u8();
        self.entries.push(entry);
    }

    /// Get the number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get the build ID.
    #[must_use]
    pub fn build_id(&self) -> &[u8; 16] {
        &self.build_id
    }

    /// Write the index file and return the hash for the pack file.
    ///
    /// The entries are sorted by GUID before writing to enable efficient
    /// binary search during asset lookup.
    ///
    /// # Arguments
    ///
    /// * `writer` - The writer to write the index to.
    ///
    /// # Returns
    ///
    /// The xxhash64 hash of the entire index data, which should be stored
    /// in the pack file's header for validation.
    ///
    /// # Errors
    ///
    /// Returns an error if writing fails.
    pub fn write<W: Write>(&self, mut writer: W) -> Result<u64, PackError> {
        // Build the index data in memory first so we can compute the hash
        let data = self.build_index_data()?;

        // Compute hash of the entire index
        let hash = Self::compute_hash(&data);

        // Write the data
        writer.write_all(&data)?;

        Ok(hash)
    }

    /// Build the complete index data as a byte vector.
    fn build_index_data(&self) -> Result<Vec<u8>, PackError> {
        // Sort entries by GUID for binary search
        let mut sorted_entries = self.entries.clone();
        sorted_entries.sort_by(|a, b| a.guid.cmp(&b.guid));

        // Calculate total size
        let total_size = IndexHeader::SIZE + (sorted_entries.len() * IndexEntry::SIZE);
        let mut data = Vec::with_capacity(total_size);

        // Write header
        let entry_count = sorted_entries
            .len()
            .try_into()
            .map_err(|_| PackError::CompressionFailed("too many index entries".to_string()))?;
        let header = IndexHeader::new(entry_count, self.build_id);
        data.extend_from_slice(bytes_of(&header));

        // Write entries
        for entry in &sorted_entries {
            data.extend_from_slice(bytes_of(entry));
        }

        Ok(data)
    }

    /// Compute hash of the index data using xxhash64.
    fn compute_hash(data: &[u8]) -> u64 {
        xxh64(data, 0)
    }

    /// Get a reference to the entries (unsorted).
    #[must_use]
    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }
}

impl Default for IndexWriter {
    fn default() -> Self {
        Self::new([0u8; 16])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::from_bytes;
    use std::io::Cursor;

    #[test]
    fn test_index_writer_new() {
        let build_id = [1u8; 16];
        let writer = IndexWriter::new(build_id);

        assert_eq!(writer.build_id(), &build_id);
        assert!(writer.is_empty());
        assert_eq!(writer.len(), 0);
    }

    #[test]
    fn test_index_writer_add_entries() {
        let build_id = [2u8; 16];
        let mut writer = IndexWriter::new(build_id);

        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);

        writer.add(
            guid1,
            AssetTypeId::Texture2D,
            64,
            1000,
            2000,
            CompressionCodec::Zstd,
        );

        writer.add(
            guid2,
            AssetTypeId::Mesh,
            1064,
            500,
            500,
            CompressionCodec::None,
        );

        assert_eq!(writer.len(), 2);
        assert!(!writer.is_empty());
    }

    #[test]
    fn test_index_writer_add_entry() {
        let build_id = [3u8; 16];
        let mut writer = IndexWriter::new(build_id);

        let entry = IndexEntry::new([4u8; 16], 1, 0, 128, 100, 100);
        writer.add_entry(entry);

        assert_eq!(writer.len(), 1);
    }

    #[test]
    fn test_index_writer_sorted_output() {
        let build_id = [4u8; 16];
        let mut writer = IndexWriter::new(build_id);

        // Add entries in reverse order
        let guid3 = AssetGuid::from_bytes([3u8; 16]);
        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);

        writer.add(
            guid3,
            AssetTypeId::Unknown,
            0,
            100,
            100,
            CompressionCodec::None,
        );
        writer.add(
            guid1,
            AssetTypeId::Unknown,
            0,
            100,
            100,
            CompressionCodec::None,
        );
        writer.add(
            guid2,
            AssetTypeId::Unknown,
            0,
            100,
            100,
            CompressionCodec::None,
        );

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();

        // Read header
        let header: &IndexHeader = from_bytes(&data[..IndexHeader::SIZE]);
        assert!(header.validate());
        assert_eq!(header.entry_count, 3);

        // Read entries and verify they are sorted
        let entry1_offset = IndexHeader::SIZE;
        let entry2_offset = entry1_offset + IndexEntry::SIZE;
        let entry3_offset = entry2_offset + IndexEntry::SIZE;

        let entry1: &IndexEntry =
            from_bytes(&data[entry1_offset..entry1_offset + IndexEntry::SIZE]);
        let entry2: &IndexEntry =
            from_bytes(&data[entry2_offset..entry2_offset + IndexEntry::SIZE]);
        let entry3: &IndexEntry =
            from_bytes(&data[entry3_offset..entry3_offset + IndexEntry::SIZE]);

        // Entries should be sorted by GUID
        assert_eq!(entry1.guid, [1u8; 16]);
        assert_eq!(entry2.guid, [2u8; 16]);
        assert_eq!(entry3.guid, [3u8; 16]);
    }

    #[test]
    fn test_index_writer_hash_computation() {
        let build_id = [5u8; 16];
        let mut writer = IndexWriter::new(build_id);

        writer.add(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Texture2D,
            64,
            100,
            200,
            CompressionCodec::Zstd,
        );

        let mut buffer1 = Cursor::new(Vec::new());
        let hash1 = writer.write(&mut buffer1).expect("should write index");

        // Writing the same data should produce the same hash
        let mut buffer2 = Cursor::new(Vec::new());
        let hash2 = writer
            .write(&mut buffer2)
            .expect("should write index again");

        assert_eq!(hash1, hash2);
        assert_ne!(hash1, 0);

        // Verify hash matches the data
        let data = buffer1.into_inner();
        let computed_hash = xxh64(&data, 0);
        assert_eq!(hash1, computed_hash);
    }

    #[test]
    fn test_index_writer_empty() {
        let build_id = [6u8; 16];
        let writer = IndexWriter::new(build_id);

        let mut buffer = Cursor::new(Vec::new());
        let hash = writer.write(&mut buffer).expect("should write empty index");

        let data = buffer.into_inner();

        // Should only have header
        assert_eq!(data.len(), IndexHeader::SIZE);

        let header: &IndexHeader = from_bytes(&data[..IndexHeader::SIZE]);
        assert!(header.validate());
        assert_eq!(header.entry_count, 0);
        assert_eq!(header.build_id, build_id);
        assert_ne!(hash, 0);
    }

    #[test]
    fn test_index_writer_header_validation() {
        let build_id = [7u8; 16];
        let mut writer = IndexWriter::new(build_id);

        writer.add(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Mesh,
            128,
            500,
            1000,
            CompressionCodec::Lz4,
        );

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();

        let header: &IndexHeader = from_bytes(&data[..IndexHeader::SIZE]);
        assert!(header.validate());
        assert_eq!(header.build_id, build_id);
        assert_eq!(header.entry_count, 1);
    }

    #[test]
    fn test_index_writer_entry_fields() {
        let build_id = [8u8; 16];
        let mut writer = IndexWriter::new(build_id);

        let guid = AssetGuid::from_bytes([9u8; 16]);
        writer.add(
            guid,
            AssetTypeId::Audio,
            256,
            750,
            1500,
            CompressionCodec::Zstd,
        );

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();

        let entry: &IndexEntry =
            from_bytes(&data[IndexHeader::SIZE..IndexHeader::SIZE + IndexEntry::SIZE]);

        assert_eq!(entry.guid, [9u8; 16]);
        assert_eq!(entry.asset_type, AssetTypeId::Audio.to_u16());
        assert_eq!(entry.offset, 256);
        assert_eq!(entry.compressed_size, 750);
        assert_eq!(entry.uncompressed_size, 1500);
        assert_eq!(entry.codec, CompressionCodec::Zstd.as_u8());
    }

    #[test]
    fn test_index_writer_different_data_different_hash() {
        let build_id = [10u8; 16];

        let mut writer1 = IndexWriter::new(build_id);
        writer1.add(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Texture2D,
            64,
            100,
            100,
            CompressionCodec::None,
        );

        let mut writer2 = IndexWriter::new(build_id);
        writer2.add(
            AssetGuid::from_bytes([2u8; 16]),
            AssetTypeId::Texture2D,
            64,
            100,
            100,
            CompressionCodec::None,
        );

        let mut buffer1 = Cursor::new(Vec::new());
        let hash1 = writer1.write(&mut buffer1).expect("should write index 1");

        let mut buffer2 = Cursor::new(Vec::new());
        let hash2 = writer2.write(&mut buffer2).expect("should write index 2");

        // Different GUIDs should produce different hashes
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_index_writer_default() {
        let writer = IndexWriter::default();
        assert_eq!(writer.build_id(), &[0u8; 16]);
        assert!(writer.is_empty());
    }

    #[test]
    fn test_index_writer_entries_accessor() {
        let build_id = [11u8; 16];
        let mut writer = IndexWriter::new(build_id);

        writer.add(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Mesh,
            64,
            100,
            200,
            CompressionCodec::None,
        );

        let entries = writer.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].guid, [1u8; 16]);
    }
}
