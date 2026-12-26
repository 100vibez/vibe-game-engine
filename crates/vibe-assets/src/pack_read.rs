//! Reading the assets of a game from a pack (REQ-ASSET-013).

use std::fs::File;
use std::io::{self, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use xxhash_rust::xxh64::xxh64;

use crate::pack::{CompressionCodec, PackError, PackReader};
use crate::{guid_of_name, AssetPath, AssetReader, AssetRoot, IndexEntry, IndexReader};

impl AssetReader {
    /// A reader that reads every asset from the pack file `pack` with the index file
    /// `index`, as [`build_asset_pack_files`](crate::build_asset_pack_files) writes them.
    ///
    /// `root` is the asset root of the game: the reader is asked for the file of an asset
    /// against that root, and finds the asset in the pack by its name under it, or, when the
    /// pack has no such name, by the whole path, under which the pack has an asset that a
    /// scene names by an absolute path. No file under the root is opened. A name that the
    /// pack does not have is an error of the kind [`io::ErrorKind::NotFound`] that names the
    /// asset and the pack.
    ///
    /// The bytes of each asset are checked against the hash that the pack has for them. An
    /// asset that is cut short or changed is an error of the kind
    /// [`io::ErrorKind::InvalidData`].
    ///
    /// # Errors
    ///
    /// When a file cannot be opened, when the pack or the index is not valid, and when the
    /// two are not of the same build.
    pub fn of_pack_files(
        pack: impl AsRef<Path>,
        index: impl AsRef<Path>,
        root: &AssetRoot,
    ) -> Result<Self, PackError> {
        let pack = pack.as_ref();
        let index = std::fs::read(index)?;
        let label = pack.display().to_string();
        Ok(Pack::open(File::open(pack)?, &index, root, label)?.into_reader())
    }

    /// A reader that reads every asset from a pack and its index that are in memory, as
    /// [`AssetReader::of_pack_files`] reads them from files. A game on the web carries its
    /// pack this way.
    ///
    /// # Errors
    ///
    /// When the pack or the index is not valid, and when the two are not of the same build.
    pub fn of_pack_bytes(pack: Vec<u8>, index: &[u8], root: &AssetRoot) -> Result<Self, PackError> {
        let label = "a pack in memory".to_owned();
        Ok(Pack::open(Cursor::new(pack), index, root, label)?.into_reader())
    }
}

/// An open pack of assets.
struct Pack<R: Read + Seek> {
    /// The pack. One thread reads from it at a time.
    chunks: Mutex<PackReader<R>>,
    index: IndexReader,
    /// The folder of the asset root, which the names are read against.
    root: PathBuf,
    /// What the pack is called in an error.
    label: String,
}

impl<R: Read + Seek + Send + 'static> Pack<R> {
    fn open(pack: R, index: &[u8], root: &AssetRoot, label: String) -> Result<Self, PackError> {
        let chunks = PackReader::open(pack)?;
        let index = IndexReader::load(index)?;
        if chunks.build_id() != index.build_id() {
            return Err(PackError::BuildIdMismatch);
        }
        let actual = index.compute_hash();
        if !chunks.validate_index_hash(actual) {
            let expected = chunks.header().index_hash;
            return Err(PackError::IndexHashMismatch { expected, actual });
        }
        Ok(Self {
            chunks: Mutex::new(chunks),
            index,
            root: root.folder().to_owned(),
            label,
        })
    }

    fn into_reader(self) -> AssetReader {
        AssetReader::of_pack(move |file| self.read(file))
    }

    /// Reads the asset whose file under the root is `file`.
    fn read(&self, file: &Path) -> io::Result<Vec<u8>> {
        let name = file.strip_prefix(&self.root).unwrap_or(file);
        let name = AssetPath::new(name.to_string_lossy());
        let entry = self.entry_of(&name, file).ok_or_else(|| {
            let reason = format!("the pack '{}' has no asset '{}'", self.label, name.as_str());
            io::Error::new(io::ErrorKind::NotFound, reason)
        })?;
        let sizes = (entry.compressed_size, entry.uncompressed_size);
        let read = self.read_chunk(entry.offset, sizes);
        read.map_err(|error| {
            let (name, pack) = (name.as_str(), &self.label);
            let reason = format!("the asset '{name}' of the pack '{pack}' is damaged: {error}");
            io::Error::new(io::ErrorKind::InvalidData, reason)
        })
    }

    /// The entry of the asset `name`, whose file is `file`. A file under the root can also be
    /// one that a scene names by its absolute path: the build then has it under that path.
    fn entry_of(&self, name: &AssetPath, file: &Path) -> Option<&IndexEntry> {
        let under_the_root = self.index.get(&guid_of_name(name.as_str()));
        under_the_root.or_else(|| self.index.get(&guid_of_name(&file.to_string_lossy())))
    }

    /// Reads the chunk at `offset` and checks it: its sizes against those of the index, and
    /// its bytes against its hash. Only the reading from the pack holds the lock.
    fn read_chunk(&self, offset: u64, sizes: (u32, u32)) -> Result<Vec<u8>, PackError> {
        let damaged = |message: &str| PackError::InvalidChunk {
            offset,
            message: message.to_owned(),
        };
        let (header, payload) = {
            let mut chunks = self
                .chunks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let header = chunks.read_chunk_header(offset)?;
            if (header.payload_size, header.uncompressed_size) != sizes {
                return Err(damaged("the sizes are not those of the index"));
            }
            (header, chunks.read_raw_chunk(offset)?)
        };
        let codec = CompressionCodec::from_u8(header.codec);
        let codec = codec.ok_or(PackError::UnknownCodec(header.codec))?;
        let data = codec.decompress(&payload, header.uncompressed_size as usize)?;
        if data.len() != header.uncompressed_size as usize {
            return Err(damaged("the size of the data is not that of the chunk"));
        }
        if xxh64(&data, 0) != header.content_hash {
            return Err(PackError::ContentHashMismatch);
        }
        Ok(data)
    }
}
