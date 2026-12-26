//! The one table from the identity of an asset to its name (REQ-ASSET-014, ADR-0189).
//!
//! An identity is the GUID in the `.vmeta` file beside an asset. It stays when the two files
//! are moved or renamed together. A name with an identity is
//! `asset://guid/<GUID>#<path>`: the GUID is the reference, and the path after the `#` says
//! to a person which asset is meant. It can be left out, and is never used to find the asset.

mod scan;

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use crate::{AssetGuid, AssetPath, AssetReader, AssetRoot};

const START: &str = "asset://guid/";

/// The name under which a pack has its table. No file of a game can have it.
pub(crate) const TABLE_IN_A_PACK: &str = "asset:/identities";

/// A name that names an asset by its identity: `asset://guid/<GUID>#<path>`.
///
/// ```
/// use vibe_assets::IdentityName;
///
/// let text = "asset://guid/550e8400-e29b-41d4-a716-446655440000#models/king.glb";
/// let name = IdentityName::parse(text).expect("a name with an identity").expect("a GUID");
/// assert_eq!(name.hint.as_deref(), Some("models/king.glb"));
/// assert_eq!(name.to_string(), text);
/// assert!(IdentityName::parse("models/king.glb").is_none(), "a path");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityName {
    /// The identity: the GUID of the `.vmeta` beside the asset.
    pub guid: AssetGuid,
    /// The path that the asset had when the name was written. Only for a person who reads it.
    pub hint: Option<String>,
}

impl IdentityName {
    /// Reads a name. `None` for a name that is not of this form, which is a path.
    ///
    /// # Errors
    ///
    /// [`IdentityError::NotAGuid`] when the name is of this form and has no valid GUID.
    #[must_use]
    pub fn parse(name: &str) -> Option<Result<Self, IdentityError>> {
        let rest = name.trim().strip_prefix(START)?;
        let (guid, hint) = match rest.split_once('#') {
            Some((guid, hint)) => (guid, Some(hint.to_owned())),
            None => (rest, None),
        };
        let guid = guid.parse::<AssetGuid>();
        let name = || IdentityError::NotAGuid(name.to_owned());
        Some(guid.map(|guid| Self { guid, hint }).map_err(|_| name()))
    }
}

impl std::fmt::Display for IdentityName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{START}{}", self.guid)?;
        self.hint
            .as_ref()
            .map_or(Ok(()), |hint| write!(f, "#{hint}"))
    }
}

/// Why an identity gives no asset.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IdentityError {
    /// The name begins as one with an identity, and what follows is not a GUID.
    #[error("'{0}' has no valid GUID")]
    NotAGuid(String),
    /// No `.vmeta` under the asset root has the GUID, or the pack does not have the asset.
    #[error("no asset has the GUID {guid}{}", was(.hint.as_deref()))]
    Unknown {
        /// The GUID of the name.
        guid: AssetGuid,
        /// The path that the name gives as a hint.
        hint: Option<String>,
    },
    /// Several assets have the GUID, so it does not say which is meant.
    #[error("the GUID {guid} is that of several assets: {}", .names.join(", "))]
    Several {
        /// The GUID of the name.
        guid: AssetGuid,
        /// The assets that have it, sorted.
        names: Vec<String>,
    },
}

fn was(hint: Option<&str>) -> String {
    hint.map_or_else(String::new, |hint| format!(" (it was '{hint}')"))
}

/// The assets of a game by their identity: from the `.vmeta` files under the asset root, or
/// from the table of a pack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AssetIdentities {
    /// More than one name is a mistake, which is told when the GUID is asked for.
    names: BTreeMap<AssetGuid, Vec<String>>,
}

impl AssetIdentities {
    /// The table of the assets that `reader` reads: that of its pack, or, when it has none, one
    /// made from the `.vmeta` files under `root`.
    ///
    /// A `.vmeta` whose asset is not there counts: its identity gives the name that the asset
    /// should have, and loading it says that the file is missing. A `.vmeta` that cannot be read
    /// is a warning. Hidden folders are left out.
    ///
    /// # Errors
    ///
    /// When the table of a pack is damaged, and when the folder of the root cannot be read.
    pub fn read(root: &AssetRoot, reader: &AssetReader) -> io::Result<Self> {
        match reader.read(root.file_of(TABLE_IN_A_PACK)) {
            Ok(bytes) => Self::from_table(&bytes),
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            // A pack without the table has no asset with an identity.
            Err(_) if reader.reads_a_pack() => Ok(Self::default()),
            Err(_) => Self::scan(root.folder()),
        }
    }

    /// The table of the `.vmeta` files under a folder, with names relative to it.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read.
    pub fn scan(folder: &Path) -> io::Result<Self> {
        let mut found = Self::default();
        scan::each_identity(folder, &mut |guid, name| found.add(guid, &name))?;
        Ok(found)
    }

    /// Adds an asset. A name that the GUID has already is not added again.
    pub fn add(&mut self, guid: AssetGuid, name: &str) {
        let name = AssetPath::new(name).as_str().to_owned();
        let names = self.names.entry(guid).or_default();
        if let Err(place) = names.binary_search(&name) {
            names.insert(place, name);
        }
    }

    /// The path of the asset that `name` names by its identity.
    ///
    /// # Errors
    ///
    /// When no asset has the GUID, or several have it.
    pub fn path_of(&self, name: &IdentityName) -> Result<AssetPath, IdentityError> {
        let guid = name.guid;
        match self.names.get(&guid).map(Vec::as_slice) {
            Some([path]) => Ok(AssetPath::new(path.as_str())),
            Some(names) if !names.is_empty() => Err(IdentityError::Several {
                guid,
                names: names.to_vec(),
            }),
            _ => Err(IdentityError::Unknown {
                guid,
                hint: name.hint.clone(),
            }),
        }
    }

    /// The identities that several assets have, each with the names of these, sorted.
    pub fn shared(&self) -> impl Iterator<Item = (AssetGuid, &[String])> {
        let shared = self.names.iter().filter(|(_, names)| names.len() > 1);
        shared.map(|(guid, names)| (*guid, names.as_slice()))
    }

    /// The number of identities.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether no asset has an identity.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// The part of the table for the assets that `keep` takes, as a pack has it: a line for
    /// each asset with its GUID, a space and its name. The same assets give the same bytes.
    pub(crate) fn to_table(&self, keep: impl Fn(&str) -> bool) -> Vec<u8> {
        let mut table = String::new();
        for (guid, names) in &self.names {
            for name in names.iter().filter(|name| keep(name)) {
                table.push_str(&format!("{guid} {name}\n"));
            }
        }
        table.into_bytes()
    }

    fn from_table(bytes: &[u8]) -> io::Result<Self> {
        let damaged = |line: &str| {
            let reason = format!("the table of the identities of the pack is damaged: '{line}'");
            io::Error::new(io::ErrorKind::InvalidData, reason)
        };
        let text = std::str::from_utf8(bytes).map_err(|_| damaged("it is not text"))?;
        let mut found = Self::default();
        for line in text.lines() {
            let (guid, name) = line.split_once(' ').ok_or_else(|| damaged(line))?;
            found.add(guid.parse().map_err(|_| damaged(line))?, name);
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
