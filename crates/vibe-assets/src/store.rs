//! Asset store combining pack and index for runtime asset loading.
//!
//! This module provides the [`AssetStore`] struct which combines a pack file
//! and its index for efficient asset loading at runtime. It validates that
//! the pack and index files match and provides a high-level API for loading
//! assets by GUID.

use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use crate::index::{IndexEntry, IndexHeader, IndexReader};
use crate::pack::{PackError, PackHeader, PackReader};
use crate::AssetGuid;

/// Asset store combining pack and index for runtime asset loading.
///
/// The `AssetStore` provides a high-level interface for loading assets
/// by GUID, handling the coordination between the index lookup and
/// pack file reading. It validates that the pack and index match on open.
///
/// # Example
///
/// ```
/// use std::io::Cursor;
/// use vibe_assets::store::AssetStore;
/// use vibe_assets::index::IndexWriter;
/// use vibe_assets::pack::{PackWriter, CompressionCodec};
/// use vibe_assets::AssetTypeId;
/// use vibe_assets::AssetGuid;
///
/// // Create a pack file
/// let build_id = [1u8; 16];
/// let mut pack_buffer = Cursor::new(Vec::new());
/// let mut pack_writer = PackWriter::new(&mut pack_buffer, build_id).unwrap();
///
/// let guid = AssetGuid::from_bytes([2u8; 16]);
/// let data = b"hello world";
/// let offset = pack_writer.write_chunk(0, data, CompressionCodec::None).unwrap();
///
/// // Create the index
/// let mut index_writer = IndexWriter::new(build_id);
/// index_writer.add(guid, AssetTypeId::Unknown, offset, data.len() as u32, data.len() as u32, CompressionCodec::None);
///
/// let mut index_buffer = Cursor::new(Vec::new());
/// let index_hash = index_writer.write(&mut index_buffer).unwrap();
/// pack_writer.finalize(index_hash).unwrap();
///
/// // Open the store and load assets
/// pack_buffer.set_position(0);
/// let index_data = index_buffer.into_inner();
/// let mut store = AssetStore::open(pack_buffer, &index_data).unwrap();
///
/// let loaded = store.load_raw(&guid).unwrap();
/// assert_eq!(loaded, data);
/// ```
pub struct AssetStore<R: Read + Seek> {
    pack: PackReader<R>,
    index: IndexReader,
}

impl<R: Read + Seek> AssetStore<R> {
    /// Open a pack file and its associated index.
    ///
    /// This validates that the build IDs match between the pack and index,
    /// and that the index hash in the pack header matches the computed
    /// hash of the index data.
    ///
    /// # Arguments
    ///
    /// * `pack_reader` - Reader for the pack file.
    /// * `index_data` - The raw index file data.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Reading the pack or index fails
    /// - The build IDs don't match
    /// - The index hash doesn't match
    pub fn open(pack_reader: R, index_data: &[u8]) -> Result<Self, PackError> {
        let pack = PackReader::open(pack_reader)?;
        let index = IndexReader::load(index_data)?;

        // Validate build ID matches
        if pack.build_id() != index.build_id() {
            return Err(PackError::BuildIdMismatch);
        }

        // Validate index hash
        let computed_hash = index.compute_hash();
        if !pack.validate_index_hash(computed_hash) {
            return Err(PackError::IndexHashMismatch {
                expected: pack.header().index_hash,
                actual: computed_hash,
            });
        }

        Ok(Self { pack, index })
    }

    /// Load raw asset data by GUID.
    ///
    /// This looks up the asset in the index and reads its data from
    /// the pack file, decompressing if necessary.
    ///
    /// # Arguments
    ///
    /// * `guid` - The asset GUID to load.
    ///
    /// # Returns
    ///
    /// The decompressed asset data.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The asset is not found in the index
    /// - Reading or decompressing fails
    pub fn load_raw(&mut self, guid: &AssetGuid) -> Result<Vec<u8>, PackError> {
        let entry = self
            .index
            .get(guid)
            .ok_or(PackError::AssetNotFound(*guid))?;

        self.pack.read_chunk(entry.offset)
    }

    /// Check if asset exists.
    ///
    /// # Arguments
    ///
    /// * `guid` - The asset GUID to check.
    ///
    /// # Returns
    ///
    /// `true` if the asset exists in the index, `false` otherwise.
    #[must_use]
    pub fn contains(&self, guid: &AssetGuid) -> bool {
        self.index.contains(guid)
    }

    /// Get entry info without loading.
    ///
    /// # Arguments
    ///
    /// * `guid` - The asset GUID to look up.
    ///
    /// # Returns
    ///
    /// The index entry if found, or `None` if the asset is not in the index.
    #[must_use]
    pub fn get_entry(&self, guid: &AssetGuid) -> Option<&IndexEntry> {
        self.index.get(guid)
    }

    /// Get number of assets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Check if empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Iterate over all GUIDs.
    pub fn guids(&self) -> impl Iterator<Item = &AssetGuid> {
        self.index.iter().map(|(guid, _)| guid)
    }

    /// Get pack header.
    #[must_use]
    pub fn pack_header(&self) -> &PackHeader {
        self.pack.header()
    }

    /// Get index header.
    #[must_use]
    pub fn index_header(&self) -> &IndexHeader {
        self.index.header()
    }
}

impl AssetStore<File> {
    /// Open from file paths (convenience for File).
    ///
    /// # Arguments
    ///
    /// * `pack_path` - Path to the pack file.
    /// * `index_path` - Path to the index file.
    ///
    /// # Errors
    ///
    /// Returns an error if opening or reading the files fails,
    /// or if validation fails.
    pub fn open_files(pack_path: &Path, index_path: &Path) -> Result<Self, PackError> {
        let pack_file = File::open(pack_path)?;

        let mut index_file = File::open(index_path)?;
        let mut index_data = Vec::new();
        index_file.read_to_end(&mut index_data)?;

        Self::open(pack_file, &index_data)
    }
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;
    use crate::index::IndexWriter;
    use crate::pack::{CompressionCodec, PackWriter};
    use crate::path::AssetTypeId;
    use std::io::{Cursor, Seek, SeekFrom};

    fn create_test_pack_and_index(
        build_id: [u8; 16],
        assets: &[(AssetGuid, &[u8], CompressionCodec)],
    ) -> (Cursor<Vec<u8>>, Vec<u8>) {
        let mut pack_buffer = Cursor::new(Vec::new());
        let mut pack_writer =
            PackWriter::new(&mut pack_buffer, build_id).expect("should create pack writer");

        let mut index_writer = IndexWriter::new(build_id);

        for (guid, data, codec) in assets {
            let offset = pack_writer
                .write_chunk(0, data, *codec)
                .expect("should write chunk");

            let payload_size = if *codec == CompressionCodec::None {
                data.len() as u32
            } else {
                // For compressed data, we need to get the actual compressed size
                // This is a simplification - in real use, we'd get this from the writer
                let compressed = codec.compress(data).expect("should compress");
                compressed.len() as u32
            };

            index_writer.add(
                *guid,
                AssetTypeId::Unknown,
                offset,
                payload_size,
                data.len() as u32,
                *codec,
            );
        }

        // Write index and get hash
        let mut index_buffer = Cursor::new(Vec::new());
        let index_hash = index_writer
            .write(&mut index_buffer)
            .expect("should write index");

        // Finalize pack with index hash
        pack_writer.finalize(index_hash).expect("should finalize");

        pack_buffer.seek(SeekFrom::Start(0)).unwrap();
        (pack_buffer, index_buffer.into_inner())
    }

    #[test]
    fn test_asset_store_open_empty() {
        let build_id = [1u8; 16];
        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &[]);

        let store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        assert!(store.is_empty());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn test_asset_store_open_with_assets() {
        let build_id = [2u8; 16];
        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);

        let assets = vec![
            (guid1, b"hello world".as_slice(), CompressionCodec::None),
            (guid2, b"second asset".as_slice(), CompressionCodec::None),
        ];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        assert_eq!(store.len(), 2);
        assert!(store.contains(&guid1));
        assert!(store.contains(&guid2));
    }

    #[test]
    fn test_asset_store_load_raw() {
        let build_id = [3u8; 16];
        let guid = AssetGuid::from_bytes([1u8; 16]);
        let data = b"test asset data";

        let assets = vec![(guid, data.as_slice(), CompressionCodec::None)];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let mut store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        let loaded = store.load_raw(&guid).expect("should load asset");
        assert_eq!(loaded.as_slice(), data.as_slice());
    }

    #[test]
    fn test_asset_store_load_compressed_zstd() {
        let build_id = [4u8; 16];
        let guid = AssetGuid::from_bytes([1u8; 16]);
        let data = vec![b'a'; 10000];

        let assets = vec![(guid, data.as_slice(), CompressionCodec::Zstd)];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let mut store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        let loaded = store.load_raw(&guid).expect("should load asset");
        assert_eq!(loaded, data);
    }

    #[test]
    fn test_asset_store_load_compressed_lz4() {
        let build_id = [5u8; 16];
        let guid = AssetGuid::from_bytes([1u8; 16]);
        let data = vec![b'x'; 5000];

        let assets = vec![(guid, data.as_slice(), CompressionCodec::Lz4)];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let mut store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        let loaded = store.load_raw(&guid).expect("should load asset");
        assert_eq!(loaded, data);
    }

    #[test]
    fn test_asset_store_asset_not_found() {
        let build_id = [6u8; 16];
        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &[]);

        let mut store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        let guid = AssetGuid::from_bytes([99u8; 16]);
        let result = store.load_raw(&guid);

        assert!(matches!(result, Err(PackError::AssetNotFound(_))));
    }

    #[test]
    fn test_asset_store_build_id_mismatch() {
        let pack_build_id = [1u8; 16];
        let index_build_id = [2u8; 16];

        // Create pack with one build ID
        let mut pack_buffer = Cursor::new(Vec::new());
        let pack_writer =
            PackWriter::new(&mut pack_buffer, pack_build_id).expect("should create pack writer");
        pack_writer.finalize(0).expect("should finalize");

        // Create index with different build ID
        let index_writer = IndexWriter::new(index_build_id);
        let mut index_buffer = Cursor::new(Vec::new());
        index_writer
            .write(&mut index_buffer)
            .expect("should write index");

        pack_buffer.seek(SeekFrom::Start(0)).unwrap();
        let result = AssetStore::open(pack_buffer, &index_buffer.into_inner());

        assert!(matches!(result, Err(PackError::BuildIdMismatch)));
    }

    #[test]
    fn test_asset_store_index_hash_mismatch() {
        let build_id = [7u8; 16];

        // Create pack
        let mut pack_buffer = Cursor::new(Vec::new());
        let pack_writer =
            PackWriter::new(&mut pack_buffer, build_id).expect("should create pack writer");
        // Finalize with wrong hash
        pack_writer.finalize(0xDEAD_BEEF).expect("should finalize");

        // Create index
        let index_writer = IndexWriter::new(build_id);
        let mut index_buffer = Cursor::new(Vec::new());
        index_writer
            .write(&mut index_buffer)
            .expect("should write index");

        pack_buffer.seek(SeekFrom::Start(0)).unwrap();
        let result = AssetStore::open(pack_buffer, &index_buffer.into_inner());

        assert!(matches!(result, Err(PackError::IndexHashMismatch { .. })));
    }

    #[test]
    fn test_asset_store_get_entry() {
        let build_id = [8u8; 16];
        let guid = AssetGuid::from_bytes([1u8; 16]);
        let data = b"test";

        let assets = vec![(guid, data.as_slice(), CompressionCodec::None)];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        let entry = store.get_entry(&guid).expect("should find entry");
        assert_eq!(entry.guid, *guid.as_bytes());
        assert_eq!(entry.uncompressed_size, data.len() as u32);

        let nonexistent = AssetGuid::from_bytes([99u8; 16]);
        assert!(store.get_entry(&nonexistent).is_none());
    }

    #[test]
    fn test_asset_store_guids_iterator() {
        let build_id = [9u8; 16];
        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);
        let guid3 = AssetGuid::from_bytes([3u8; 16]);

        let assets = vec![
            (guid1, b"a".as_slice(), CompressionCodec::None),
            (guid2, b"b".as_slice(), CompressionCodec::None),
            (guid3, b"c".as_slice(), CompressionCodec::None),
        ];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        let all_guids: Vec<_> = store.guids().collect();
        assert_eq!(all_guids.len(), 3);
        assert!(all_guids.contains(&&guid1));
        assert!(all_guids.contains(&&guid2));
        assert!(all_guids.contains(&&guid3));
    }

    #[test]
    fn test_asset_store_headers() {
        let build_id = [10u8; 16];
        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &[]);

        let store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        assert!(store.pack_header().validate());
        assert_eq!(store.pack_header().build_id, build_id);

        assert!(store.index_header().validate());
        assert_eq!(store.index_header().build_id, build_id);
    }

    #[test]
    fn test_asset_store_multiple_assets_roundtrip() {
        let build_id = [11u8; 16];

        let guid1 = AssetGuid::from_bytes([1u8; 16]);
        let guid2 = AssetGuid::from_bytes([2u8; 16]);
        let guid3 = AssetGuid::from_bytes([3u8; 16]);

        let data1 = b"first asset";
        let data2 = vec![b'x'; 5000];
        let data3 = vec![b'y'; 10000];

        let assets = vec![
            (guid1, data1.as_slice(), CompressionCodec::None),
            (guid2, data2.as_slice(), CompressionCodec::Zstd),
            (guid3, data3.as_slice(), CompressionCodec::Lz4),
        ];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let mut store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        // Load in different order
        let loaded3 = store.load_raw(&guid3).expect("should load asset 3");
        assert_eq!(loaded3, data3);

        let loaded1 = store.load_raw(&guid1).expect("should load asset 1");
        assert_eq!(loaded1.as_slice(), data1.as_slice());

        let loaded2 = store.load_raw(&guid2).expect("should load asset 2");
        assert_eq!(loaded2, data2);
    }

    #[test]
    fn test_asset_store_contains() {
        let build_id = [12u8; 16];
        let guid = AssetGuid::from_bytes([1u8; 16]);

        let assets = vec![(guid, b"data".as_slice(), CompressionCodec::None)];

        let (pack_buffer, index_data) = create_test_pack_and_index(build_id, &assets);

        let store = AssetStore::open(pack_buffer, &index_data).expect("should open store");

        assert!(store.contains(&guid));
        assert!(!store.contains(&AssetGuid::from_bytes([99u8; 16])));
    }
}
