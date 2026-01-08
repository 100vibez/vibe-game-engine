//! Index file reader for loading asset indices.
//!
//! This module provides the [`IndexReader`] struct for reading index files
//! that map asset GUIDs to their locations within pack files.

use bytemuck::from_bytes;
use std::collections::HashMap;
use std::io::Read;
use xxhash_rust::xxh64::xxh64;

use crate::pack::PackError;
use crate::AssetGuid;

use super::{IndexEntry, IndexHeader, INDEX_VERSION};

/// Reader for index files that map GUIDs to pack offsets.
///
/// The `IndexReader` loads all index entries into memory for fast lookup
/// by asset GUID using a `HashMap`.
///
/// # Example
///
/// ```
/// use std::io::Cursor;
/// use vibe_assets::index::{IndexWriter, IndexReader};
/// use vibe_assets::pack::CompressionCodec;
/// use vibe_assets::AssetTypeId;
/// use vibe_assets::AssetGuid;
///
/// // First create an index
/// let build_id = [1u8; 16];
/// let mut writer = IndexWriter::new(build_id);
///
/// let guid = AssetGuid::from_bytes([2u8; 16]);
/// writer.add(guid, AssetTypeId::Texture2D, 64, 1000, 2000, CompressionCodec::Zstd);
///
/// let mut buffer = Cursor::new(Vec::new());
/// let hash = writer.write(&mut buffer).unwrap();
///
/// // Now load and query the index
/// let data = buffer.into_inner();
/// let reader = IndexReader::load(&data[..]).unwrap();
///
/// // Check if asset exists
/// assert!(reader.contains(&guid));
///
/// // Get entry details
/// let entry = reader.get(&guid).unwrap();
/// assert_eq!(entry.offset, 64);
/// assert_eq!(entry.uncompressed_size, 2000);
///
/// // The hash can be used to validate against pack file
/// assert_eq!(reader.compute_hash(), hash);
/// ```
pub struct IndexReader {
    header: IndexHeader,
    entries: HashMap<AssetGuid, IndexEntry>,
    /// The raw index data for hash computation
    raw_data: Vec<u8>,
}

impl IndexReader {
    /// Load index from a reader and validate.
    ///
    /// This reads the entire index into memory and builds a `HashMap` for
    /// fast GUID lookup.
    ///
    /// # Arguments
    ///
    /// * `reader` - The reader to load the index from.
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails or the index is invalid.
    pub fn load<R: Read>(mut reader: R) -> Result<Self, PackError> {
        // Read all data into memory
        let mut raw_data = Vec::new();
        reader.read_to_end(&mut raw_data)?;

        // Need at least a header
        if raw_data.len() < IndexHeader::SIZE {
            return Err(PackError::InvalidChunk {
                offset: 0,
                message: "index file too small for header".to_string(),
            });
        }

        // Parse header
        let header: IndexHeader = *from_bytes(&raw_data[..IndexHeader::SIZE]);

        // Validate magic
        if !header.has_valid_magic() {
            return Err(PackError::InvalidMagic);
        }

        // Validate version
        if header.version != INDEX_VERSION {
            return Err(PackError::UnsupportedVersion(header.version));
        }

        // Validate size
        let expected_size = IndexHeader::SIZE + (header.entry_count as usize * IndexEntry::SIZE);
        if raw_data.len() < expected_size {
            return Err(PackError::InvalidChunk {
                offset: 0,
                message: format!(
                    "index file too small: expected {} bytes, got {}",
                    expected_size,
                    raw_data.len()
                ),
            });
        }

        // Parse entries
        let mut entries = HashMap::with_capacity(header.entry_count as usize);
        let mut offset = IndexHeader::SIZE;

        for _ in 0..header.entry_count {
            let entry: IndexEntry = *from_bytes(&raw_data[offset..offset + IndexEntry::SIZE]);
            let guid = AssetGuid::from_bytes(entry.guid);
            entries.insert(guid, entry);
            offset += IndexEntry::SIZE;
        }

        Ok(Self {
            header,
            entries,
            raw_data,
        })
    }

    /// Get the index header.
    #[must_use]
    pub fn header(&self) -> &IndexHeader {
        &self.header
    }

    /// Get the build ID.
    #[must_use]
    pub fn build_id(&self) -> &[u8; 16] {
        &self.header.build_id
    }

    /// Get entry by GUID.
    ///
    /// # Arguments
    ///
    /// * `guid` - The asset GUID to look up.
    ///
    /// # Returns
    ///
    /// The index entry if found, or `None` if the GUID is not in the index.
    #[must_use]
    pub fn get(&self, guid: &AssetGuid) -> Option<&IndexEntry> {
        self.entries.get(guid)
    }

    /// Check if GUID exists.
    ///
    /// # Arguments
    ///
    /// * `guid` - The asset GUID to check.
    ///
    /// # Returns
    ///
    /// `true` if the GUID exists in the index, `false` otherwise.
    #[must_use]
    pub fn contains(&self, guid: &AssetGuid) -> bool {
        self.entries.contains_key(guid)
    }

    /// Get number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate over all entries.
    pub fn iter(&self) -> impl Iterator<Item = (&AssetGuid, &IndexEntry)> {
        self.entries.iter()
    }

    /// Compute hash of loaded index data for validation.
    ///
    /// This returns the xxhash64 of the raw index data, which should
    /// match the `index_hash` field in the pack header.
    #[must_use]
    pub fn compute_hash(&self) -> u64 {
        xxh64(&self.raw_data, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::IndexWriter;
    use crate::pack::CompressionCodec;
    use crate::path::AssetTypeId;
    use std::io::Cursor;

    #[test]
    fn test_index_reader_load_empty() {
        let build_id = [1u8; 16];
        let writer = IndexWriter::new(build_id);

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        assert!(reader.is_empty());
        assert_eq!(reader.len(), 0);
        assert_eq!(reader.build_id(), &build_id);
        assert!(reader.header().validate());
    }

    #[test]
    fn test_index_reader_load_with_entries() {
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

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        assert_eq!(reader.len(), 2);
        assert!(!reader.is_empty());

        // Check entry 1
        let entry1 = reader.get(&guid1).expect("should find guid1");
        assert_eq!(entry1.guid, *guid1.as_bytes());
        assert_eq!(entry1.offset, 64);
        assert_eq!(entry1.compressed_size, 1000);
        assert_eq!(entry1.uncompressed_size, 2000);
        assert_eq!(entry1.codec, CompressionCodec::Zstd.as_u8());

        // Check entry 2
        let entry2 = reader.get(&guid2).expect("should find guid2");
        assert_eq!(entry2.guid, *guid2.as_bytes());
        assert_eq!(entry2.offset, 1064);
        assert_eq!(entry2.compressed_size, 500);
        assert_eq!(entry2.uncompressed_size, 500);
        assert_eq!(entry2.codec, CompressionCodec::None.as_u8());
    }

    #[test]
    fn test_index_reader_contains() {
        let build_id = [3u8; 16];
        let mut writer = IndexWriter::new(build_id);

        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);

        writer.add(
            guid1,
            AssetTypeId::Unknown,
            64,
            100,
            100,
            CompressionCodec::None,
        );

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        assert!(reader.contains(&guid1));
        assert!(!reader.contains(&guid2));
    }

    #[test]
    fn test_index_reader_iter() {
        let build_id = [4u8; 16];
        let mut writer = IndexWriter::new(build_id);

        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);
        let guid3 = AssetGuid::from_bytes([3u8; 16]);

        writer.add(
            guid1,
            AssetTypeId::Unknown,
            64,
            100,
            100,
            CompressionCodec::None,
        );
        writer.add(
            guid2,
            AssetTypeId::Unknown,
            128,
            100,
            100,
            CompressionCodec::None,
        );
        writer.add(
            guid3,
            AssetTypeId::Unknown,
            192,
            100,
            100,
            CompressionCodec::None,
        );

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        let collected: Vec<_> = reader.iter().collect();
        assert_eq!(collected.len(), 3);
    }

    #[test]
    fn test_index_reader_compute_hash() {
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

        let mut buffer = Cursor::new(Vec::new());
        let writer_hash = writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        // Hash computed by reader should match hash computed by writer
        assert_eq!(reader.compute_hash(), writer_hash);
    }

    #[test]
    fn test_index_reader_invalid_magic() {
        let data = [0u8; IndexHeader::SIZE];

        let result = IndexReader::load(&data[..]);
        assert!(matches!(result, Err(PackError::InvalidMagic)));
    }

    #[test]
    fn test_index_reader_invalid_version() {
        let build_id = [6u8; 16];
        let writer = IndexWriter::new(build_id);

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let mut data = buffer.into_inner();

        // Corrupt the version field (offset 8)
        data[8] = 99;
        data[9] = 0;
        data[10] = 0;
        data[11] = 0;

        let result = IndexReader::load(&data[..]);
        assert!(matches!(result, Err(PackError::UnsupportedVersion(99))));
    }

    #[test]
    fn test_index_reader_truncated() {
        let build_id = [7u8; 16];
        let mut writer = IndexWriter::new(build_id);

        writer.add(
            AssetGuid::from_bytes([1u8; 16]),
            AssetTypeId::Unknown,
            64,
            100,
            100,
            CompressionCodec::None,
        );

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();

        // Truncate the data
        let truncated = &data[..IndexHeader::SIZE + 10];

        let result = IndexReader::load(truncated);
        assert!(matches!(result, Err(PackError::InvalidChunk { .. })));
    }

    #[test]
    fn test_index_reader_too_small() {
        let data = [0u8; 10]; // Too small for header

        let result = IndexReader::load(&data[..]);
        assert!(matches!(result, Err(PackError::InvalidChunk { .. })));
    }

    #[test]
    fn test_index_reader_get_nonexistent() {
        let build_id = [8u8; 16];
        let writer = IndexWriter::new(build_id);

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        let guid = AssetGuid::from_bytes([99u8; 16]);
        assert!(reader.get(&guid).is_none());
    }

    #[test]
    fn test_index_reader_many_entries() {
        let build_id = [9u8; 16];
        let mut writer = IndexWriter::new(build_id);

        // Add 100 entries
        for i in 0..100u8 {
            let mut guid_bytes = [0u8; 16];
            guid_bytes[0] = i;
            let guid = AssetGuid::from_bytes(guid_bytes);

            writer.add(
                guid,
                AssetTypeId::Unknown,
                u64::from(i) * 64,
                100,
                100,
                CompressionCodec::None,
            );
        }

        let mut buffer = Cursor::new(Vec::new());
        writer.write(&mut buffer).expect("should write index");

        let data = buffer.into_inner();
        let reader = IndexReader::load(&data[..]).expect("should load index");

        assert_eq!(reader.len(), 100);

        // Verify some entries
        for i in [0, 50, 99] {
            let mut guid_bytes = [0u8; 16];
            guid_bytes[0] = i;
            let guid = AssetGuid::from_bytes(guid_bytes);

            let entry = reader.get(&guid).expect("should find entry");
            assert_eq!(entry.offset, u64::from(i) * 64);
        }
    }
}
