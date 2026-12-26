//! What a build of a pack knows of each asset.

use xxhash_rust::xxh64::xxh64;

use super::guid_of_name;
use crate::identities::TABLE_IN_A_PACK;
use crate::{AssetGuid, AssetIdentities, AssetPath};

/// One asset of a build: its name, its GUID in the pack, the file that is read for it, the
/// size and the hash of its content at the first reading, and for a model what its form leaves
/// out. The content of a model is its form; that of any other asset, its file.
pub(super) struct Entry {
    pub name: AssetPath,
    pub guid: AssetGuid,
    pub file: String,
    pub size: u64,
    pub hash: u64,
    pub left_out: Vec<String>,
    /// The form of a model, made once at the first reading and written as it is.
    pub form: Option<Vec<u8>>,
}

impl Entry {
    pub fn name(&self) -> String {
        self.name.as_str().to_owned()
    }

    /// The table of the identities of the assets of the pack. It has no file.
    pub fn table(identities: &AssetIdentities) -> Self {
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
    pub fn is_asset(&self) -> bool {
        self.name.as_str() != TABLE_IN_A_PACK
    }

    /// The size and the hash of the content, by which a build tells whether two contents are
    /// the same.
    pub fn content(&self) -> (u64, u64) {
        (self.size, self.hash)
    }
}
