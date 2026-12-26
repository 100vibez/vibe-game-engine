//! The build step that writes the files of assets into a pack (REQ-ASSET-012).

mod old;
mod settings;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufWriter, Seek, Write};
use std::path::{Path, PathBuf};

use thiserror::Error;
use uuid::Uuid;
use xxhash_rust::xxh64::xxh64;

use crate::identities::TABLE_IN_A_PACK;
use crate::model::pack_form;
use crate::pack::{ChunkHeader, CompressionCodec, PackError, PackWriter};
use crate::{
    AssetGuid, AssetIdentities, AssetPath, AssetReader, AssetRoot, AssetType, AssetTypeId,
    IdentityError, IndexWriter, ModelError,
};

use old::OldPack;
use settings::metadata_of;

/// The version of the build step. It is raised when the build step gives other bytes for
/// the same files, for example with another compression. It is part of the id of a build,
/// so a pack of an older build step is written again whole. Version 2 writes models in the form
/// of the engine (REQ-ASSET-018). Version 3 writes the same content once.
/// Version 4 gives more kinds of files their kind in the index.
const PACK_BUILD_VERSION: u32 = 4;

/// How the bytes of an asset are compressed in a pack.
const CODEC: CompressionCodec = CompressionCodec::Zstd;

/// The namespace of the GUIDs that are made from names: a fixed, random UUID.
const NAMES: Uuid = Uuid::from_u128(0x6f1d_3c0a_52b7_4e0e_9a43_0d5c_8e21_b7f4);

/// The GUID under which a pack holds the asset of a name.
///
/// It is the UUID of version 5 (RFC 9562) of the name in its one spelling (see
/// [`AssetPath`]), so two spellings of one path give one GUID, and the same name gives the
/// same GUID in every build.
///
/// ```
/// use vibe_assets::guid_of_name;
///
/// assert_eq!(guid_of_name("models//king.glb"), guid_of_name("./models/king.glb"));
/// assert_ne!(guid_of_name("models/king.glb"), guid_of_name("models/queen.glb"));
/// ```
#[must_use]
pub fn guid_of_name(name: &str) -> AssetGuid {
    let name = AssetPath::new(name);
    AssetGuid::from_uuid(Uuid::new_v5(&NAMES, name.as_str().as_bytes()))
}

/// Why a pack of assets was not built.
#[derive(Debug, Error)]
pub enum AssetPackError {
    /// The file of an asset could not be read.
    #[error("The asset '{name}' cannot be read from '{file}': {error}")]
    Asset {
        /// The name of the asset, in its one spelling.
        name: String,
        /// The file that was read for it.
        file: String,
        /// What the reader said.
        error: io::Error,
    },
    /// The source file of a model could not be read into a model.
    #[error("The model '{name}' cannot be read from '{file}': {error}")]
    Model {
        /// The name of the model, in its one spelling.
        name: String,
        /// The file that was read for it.
        file: String,
        /// What the reader of its format said.
        error: ModelError,
    },
    /// The file of an asset changed while the pack was built.
    #[error("The asset '{name}' changed while the pack was built")]
    Changed {
        /// The name of the asset, in its one spelling.
        name: String,
    },
    /// A name with an identity gives no asset, or two assets have one identity
    /// (REQ-ASSET-014).
    #[error(transparent)]
    Identity(#[from] IdentityError),
    /// The pack or its index could not be written.
    #[error(transparent)]
    Pack(#[from] PackError),
    /// A file of the pack could not be made or put in its place.
    #[error("The pack cannot be written to '{}': {error}", file.display())]
    Output {
        /// The file.
        file: PathBuf,
        /// What the file system said.
        error: io::Error,
    },
}

/// What a build of a pack of assets wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetPackReport {
    /// The names of the assets in the pack, each in its one spelling, sorted.
    pub names: Vec<String>,
    /// The bytes of all the assets together, as the pack holds them before compression. A
    /// model counts with the size of its form. Content that several assets have counts once,
    /// as it is in the pack.
    pub bytes: u64,
    /// The id of the build, which the pack and its index both carry. It is made from the
    /// names and the content of the files, so the same input gives the same id.
    pub build_id: [u8; 16],
    /// Whether the pack and its index were written. `false` when the two files that were
    /// there are the pack of this input: [`build_asset_pack_files`] then writes nothing.
    pub written: bool,
    /// The names of the assets whose bytes in the pack are those of the pack that was
    /// there: they were not compressed again. An asset whose content another asset has too
    /// is kept when that content is.
    pub kept: Vec<String>,
    /// What model files have that the form of the engine in the pack does not carry, by model,
    /// sorted by name (REQ-ASSET-018, criterion 8).
    pub left_out: Vec<LeftOut>,
}

/// What the source file of a model has that its form in a pack does not carry
/// (REQ-ASSET-018, criterion 8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// The name of the model, in its one spelling.
    pub model: String,
    /// What is left out, each a short line, such as `animations: 2`.
    pub what: Vec<String>,
}

/// One asset of a build: its name, its GUID in the pack, the file that is read for it, the
/// size and the hash of its content at the first reading, and for a model what its form leaves
/// out. The content of a model is its form; that of any other asset, its file.
struct Entry {
    name: AssetPath,
    guid: AssetGuid,
    file: String,
    size: u64,
    hash: u64,
    left_out: Vec<String>,
    /// The form of a model, made once at the first reading and written as it is.
    form: Option<Vec<u8>>,
}

impl Entry {
    fn name(&self) -> String {
        self.name.as_str().to_owned()
    }

    /// The table of the identities of the assets of the pack. It has no file.
    fn table(identities: &AssetIdentities) -> Self {
        let table = identities.to_table();
        Self {
            name: AssetPath::new(TABLE_IN_A_PACK),
            guid: guid_of_name(TABLE_IN_A_PACK),
            file: String::new(),
            size: table.len() as u64,
            hash: xxh64(&table, 0),
            left_out: Vec::new(),
            form: Some(table),
        }
    }

    /// Whether the entry is an asset, and not the table of the identities.
    fn is_asset(&self) -> bool {
        self.name.as_str() != TABLE_IN_A_PACK
    }

    /// The size and the hash of the content, by which a build tells whether two contents are
    /// the same.
    fn content(&self) -> (u64, u64) {
        (self.size, self.hash)
    }
}

/// Where a pack that is being written has the content of an asset.
#[derive(Clone, Copy)]
struct Place {
    offset: u64,
    /// The size of the compressed bytes.
    payload_size: u32,
    /// Whether the compressed bytes were taken from the pack that was there.
    kept: bool,
}

/// Writes the files of the named assets into a pack and its index.
///
/// A model is read from its source file and written in the form of the engine, under the name
/// of its source file (REQ-ASSET-018). Its buffers are inside the form; the pictures that it
/// names stay assets of their own, which are named to the build like any other asset.
///
/// Each name is read against `root` through `reader`, as a game reads it. The asset is
/// found in the pack by [`guid_of_name`]. A name that is given two times, also in two
/// spellings, is written once. Assets with the same content, such as one file that is named by
/// its path under the root and by its absolute path, are each found by their own name, and
/// their content is written once. The order of the names does not change the result: the same
/// names and the same content give the same bytes.
///
/// The pack also has the identities of its assets, from the `.vmeta` files beside them, so a
/// game finds an asset of the pack by its identity too (REQ-ASSET-014).
///
/// An asset whose `.vmeta` file changes how the engine loads the asset
/// ([`ImportSettings::picture`](crate::ImportSettings::picture) is not the default) brings that
/// file into the pack, under the name of the asset with `.vmeta` after it. So a game draws the
/// asset from the pack as it does from the folder.
///
/// Every file is read once before anything is written, so a missing file leaves `pack` and
/// `index` empty. Nothing under the root is changed.
///
/// # Errors
///
/// [`AssetPackError::Asset`] for the first name whose file cannot be read, and for a `.vmeta`
/// file that is there and is not valid, [`AssetPackError::Model`] for a model file that its
/// reader refuses, and [`AssetPackError::Pack`] when writing fails.
pub fn build_asset_pack<N: AsRef<str>>(
    root: &AssetRoot,
    reader: &AssetReader,
    names: &[N],
    pack: impl Write + Seek,
    index: impl Write,
) -> Result<AssetPackReport, AssetPackError> {
    let entries = entries(root, reader, names)?;
    let build_id = build_id(&entries);
    let kept = write(&entries, reader, build_id, None, pack, index)?;
    Ok(report(&entries, build_id, true, kept))
}

/// Writes the files of the named assets into the pack file `pack` and the index file
/// `index`, as [`build_asset_pack`] does.
///
/// When the two files are there and are the pack of the same names and the same content,
/// nothing is written. Otherwise the pack is written again, and it has the bytes of a
/// build into two new files. An asset whose content is the same as in the pack that is
/// there is taken from that pack, and its file is not read and compressed again. The
/// content counts, not the time of a file. [`AssetPackReport::written`] and
/// [`AssetPackReport::kept`] say what was done.
///
/// Both files are written under other names first and put in their places when the build
/// is done. When the build fails, files that were at `pack` and `index` before stay as
/// they were.
///
/// # Errors
///
/// Those of [`build_asset_pack`], and [`AssetPackError::Output`] when a file cannot be made
/// or put in its place.
pub fn build_asset_pack_files<N: AsRef<str>>(
    root: &AssetRoot,
    reader: &AssetReader,
    names: &[N],
    pack: &Path,
    index: &Path,
) -> Result<AssetPackReport, AssetPackError> {
    let entries = entries(root, reader, names)?;
    let build_id = build_id(&entries);
    let mut old = OldPack::open(pack, index);
    if old
        .as_mut()
        .is_some_and(|old| old.is_the_pack_of(&build_id, &entries, CODEC))
    {
        let mut all = report(&entries, build_id, false, Vec::new());
        all.kept.clone_from(&all.names);
        return Ok(all);
    }
    let (new_pack, new_index) = (beside(pack), beside(index));
    let built = (|| {
        let pack_file = BufWriter::new(create(&new_pack)?);
        let index_file = BufWriter::new(create(&new_index)?);
        let kept = write(
            &entries,
            reader,
            build_id,
            old.as_mut(),
            pack_file,
            index_file,
        )?;
        // The pack that was there is closed before its file is replaced.
        drop(old);
        rename(&new_pack, pack)?;
        rename(&new_index, index)?;
        Ok(report(&entries, build_id, true, kept))
    })();
    if built.is_err() {
        // Whatever is left of the new files; one that was never made is not an error.
        let _gone = std::fs::remove_file(&new_pack);
        let _gone = std::fs::remove_file(&new_index);
    }
    built
}

/// Writes the pack and the index of the entries, and returns the names of the assets
/// whose bytes were taken from the pack that was there.
fn write(
    entries: &[Entry],
    reader: &AssetReader,
    build_id: [u8; 16],
    mut old: Option<&mut OldPack>,
    pack: impl Write + Seek,
    mut index: impl Write,
) -> Result<Vec<String>, AssetPackError> {
    let mut pack = PackWriter::new(pack, build_id)?;
    let mut index_writer = IndexWriter::new(build_id);
    let mut kept = Vec::new();
    // The content that is in the pack already. Several names can have the same.
    let mut places: HashMap<(u64, u64), Place> = HashMap::new();
    for entry in entries {
        let place = match places.get(&entry.content()) {
            Some(place) => *place,
            None => write_content(entry, reader, old.as_deref_mut(), &mut pack)?,
        };
        places.insert(entry.content(), place);
        if place.kept && entry.is_asset() {
            kept.push(entry.name());
        }
        let kind = AssetTypeId::from(AssetType::from_path(&entry.name));
        let (payload_size, size) = (place.payload_size, size_of(entry.size)?);
        index_writer.add(entry.guid, kind, place.offset, payload_size, size, CODEC);
    }
    let mut index_bytes = Vec::new();
    let index_hash = index_writer.write(&mut index_bytes)?;
    index.write_all(&index_bytes).map_err(PackError::from)?;
    pack.finalize(index_hash)?;
    Ok(kept)
}

/// Writes the content of an entry into the pack: the compressed bytes of the pack that was
/// there, when it has them, and those of the file otherwise.
fn write_content(
    entry: &Entry,
    reader: &AssetReader,
    old: Option<&mut OldPack>,
    pack: &mut PackWriter<impl Write + Seek>,
) -> Result<Place, AssetPackError> {
    let from_old = old.and_then(|old| old.payload_of(entry, CODEC));
    let kept = from_old.is_some();
    let payload = match from_old {
        Some(payload) => payload,
        None => compressed(reader, entry)?,
    };
    let payload_size = size_of(payload.len() as u64)?;
    let mut header = ChunkHeader::new(0, payload_size, size_of(entry.size)?);
    header.codec = CODEC.as_u8();
    header.content_hash = entry.hash;
    Ok(Place {
        offset: pack.write_raw_chunk(header, &payload)?,
        payload_size,
        kept,
    })
}

/// Compresses the content of an entry. A model is its form of the first reading; the file of
/// any other asset is read a second time, and a file that is not the one of the first reading
/// is an error.
fn compressed(reader: &AssetReader, entry: &Entry) -> Result<Vec<u8>, AssetPackError> {
    if let Some(form) = &entry.form {
        return Ok(CODEC.compress(form).map_err(PackError::from)?);
    }
    let (data, _) = content(reader, entry)?;
    if data.len() as u64 != entry.size || xxh64(&data, 0) != entry.hash {
        return Err(AssetPackError::Changed { name: entry.name() });
    }
    Ok(CODEC.compress(&data).map_err(PackError::from)?)
}

fn report(
    entries: &[Entry],
    build_id: [u8; 16],
    written: bool,
    kept: Vec<String>,
) -> AssetPackReport {
    let assets = || entries.iter().filter(|entry| entry.is_asset());
    let contents: HashSet<(u64, u64)> = assets().map(Entry::content).collect();
    AssetPackReport {
        names: assets().map(Entry::name).collect(),
        bytes: contents.iter().map(|(size, _)| size).sum(),
        build_id,
        written,
        kept,
        left_out: assets()
            .filter(|entry| !entry.left_out.is_empty())
            .map(|entry| LeftOut {
                model: entry.name(),
                what: entry.left_out.clone(),
            })
            .collect(),
    }
}

/// The assets of a build, each name once, sorted by name, with every file read once.
fn entries<N: AsRef<str>>(
    root: &AssetRoot,
    reader: &AssetReader,
    names: &[N],
) -> Result<Vec<Entry>, AssetPackError> {
    let paths = names.iter().map(|name| root.path_of(name.as_ref()));
    let mut paths = paths.collect::<Result<Vec<AssetPath>, _>>()?;
    let metadata = metadata_of(root, reader, &paths)?;
    paths.extend(metadata.settings);
    paths.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    paths.dedup_by(|a, b| a.as_str() == b.as_str());
    let mut entries = Vec::with_capacity(paths.len());
    for name in paths {
        let mut entry = Entry {
            guid: guid_of_name(name.as_str()),
            file: root.file_of(name.as_str()),
            name,
            size: 0,
            hash: 0,
            left_out: Vec::new(),
            form: None,
        };
        let (data, left_out) = content(reader, &entry)?;
        entry.size = data.len() as u64;
        entry.hash = xxh64(&data, 0);
        let is_model = AssetType::from_path(&entry.name) == AssetType::Mesh;
        entry.form = is_model.then_some(data);
        entry.left_out = left_out;
        entries.push(entry);
    }
    if !metadata.identities.is_empty() {
        entries.push(Entry::table(&metadata.identities));
    }
    Ok(entries)
}

/// The content of an asset in the pack: the form of the engine for a model, with what it leaves
/// out, and the bytes of the file for any other asset.
fn content(reader: &AssetReader, entry: &Entry) -> Result<(Vec<u8>, Vec<String>), AssetPackError> {
    let bytes = read(reader, entry)?;
    if AssetType::from_path(&entry.name) != AssetType::Mesh {
        return Ok((bytes, Vec::new()));
    }
    pack_form(reader, Path::new(&entry.file), &bytes).map_err(|error| AssetPackError::Model {
        name: entry.name(),
        file: entry.file.clone(),
        error,
    })
}

fn read(reader: &AssetReader, entry: &Entry) -> Result<Vec<u8>, AssetPackError> {
    reader
        .read(&entry.file)
        .map_err(|error| AssetPackError::Asset {
            name: entry.name.as_str().to_owned(),
            file: entry.file.clone(),
            error,
        })
}

/// The id of a build: two hashes over the version of the build step and the GUID, the size
/// and the content hash of each asset, in the order of the pack.
fn build_id(entries: &[Entry]) -> [u8; 16] {
    let mut all = Vec::with_capacity(4 + entries.len() * 32);
    all.extend_from_slice(&PACK_BUILD_VERSION.to_le_bytes());
    for entry in entries {
        all.extend_from_slice(entry.guid.as_bytes());
        all.extend_from_slice(&entry.size.to_le_bytes());
        all.extend_from_slice(&entry.hash.to_le_bytes());
    }
    let mut id = [0; 16];
    id[..8].copy_from_slice(&xxh64(&all, 0).to_le_bytes());
    id[8..].copy_from_slice(&xxh64(&all, 1).to_le_bytes());
    id
}

/// A size as the pack stores it. One asset of a pack is smaller than 4 GiB.
fn size_of(bytes: u64) -> Result<u32, PackError> {
    u32::try_from(bytes).map_err(|_| {
        let reason = "an asset of a pack has to be smaller than 4 GiB";
        PackError::Io(io::Error::new(io::ErrorKind::InvalidInput, reason))
    })
}

/// The name under which a file is written before it is put in its place.
fn beside(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".new");
    PathBuf::from(name)
}

fn create(file: &Path) -> Result<File, AssetPackError> {
    File::create(file).map_err(|error| AssetPackError::Output {
        file: file.to_owned(),
        error,
    })
}

fn rename(from: &Path, to: &Path) -> Result<(), AssetPackError> {
    std::fs::rename(from, to).map_err(|error| AssetPackError::Output {
        file: to.to_owned(),
        error,
    })
}
