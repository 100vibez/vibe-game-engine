//! The pack that is there when a build starts. The build takes from it what did not change,
//! in place of reading and compressing a file again (REQ-ASSET-012, criterion 6).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use xxhash_rust::xxh64::xxh64;

use super::Entry;
use crate::pack::{CompressionCodec, PackReader};
use crate::IndexReader;

/// A pack and its index that an earlier build wrote.
pub(super) struct OldPack {
    chunks: PackReader<BufReader<File>>,
    index: IndexReader,
}

impl OldPack {
    /// Opens the pack that is at the two files. `None` when a file is not there, and when
    /// the two are not a pack and its index of one build: the build then writes everything.
    pub(super) fn open(pack: &Path, index: &Path) -> Option<Self> {
        let index = std::fs::read(index).ok()?;
        let index = IndexReader::load(index.as_slice()).ok()?;
        let chunks = PackReader::open(BufReader::new(File::open(pack).ok()?)).ok()?;
        let of_one_build = chunks.build_id() == index.build_id();
        if !of_one_build || !chunks.validate_index_hash(index.compute_hash()) {
            return None;
        }
        Some(Self { chunks, index })
    }

    /// Whether the pack is the one that a build of these entries with this id writes: it
    /// has the id, and for every entry the bytes of its content.
    pub(super) fn is_the_pack_of(
        &mut self,
        build_id: &[u8; 16],
        entries: &[Entry],
        codec: CompressionCodec,
    ) -> bool {
        self.chunks.build_id() == build_id
            && self.index.len() == entries.len()
            && entries
                .iter()
                .all(|entry| self.payload_of(entry, codec).is_some())
    }

    /// The compressed bytes that the pack has for an asset, when they are the bytes of the
    /// content of the entry. They are read, expanded and hashed, so bytes of the pack that
    /// are damaged are not taken into the next pack.
    pub(super) fn payload_of(&mut self, entry: &Entry, codec: CompressionCodec) -> Option<Vec<u8>> {
        let offset = self.index.get(&entry.guid)?.offset;
        let header = self.chunks.read_chunk_header(offset).ok()?;
        let size = u64::from(header.uncompressed_size);
        if header.codec != codec.as_u8() || size != entry.size || header.content_hash != entry.hash
        {
            return None;
        }
        let payload = self.chunks.read_raw_chunk(offset).ok()?;
        let data = codec.decompress(&payload, header.uncompressed_size as usize);
        let data = data.ok()?;
        let same = data.len() as u64 == entry.size && xxh64(&data, 0) == entry.hash;
        same.then_some(payload)
    }
}
