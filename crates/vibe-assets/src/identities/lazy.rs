//! The table of the identities that an asset root and its copies share.

use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::{AssetPath, IdentityError, IdentityName};

use super::AssetIdentities;

/// The table of a root. It is made when the first name with an identity is asked for, so a
/// game that names its assets by path reads no `.vmeta` for it.
#[derive(Clone, Default)]
pub(crate) struct SharedIdentities(Arc<Table>);

#[derive(Default)]
struct Table {
    /// The folder that is scanned.
    folder: PathBuf,
    known: OnceLock<AssetIdentities>,
}

impl SharedIdentities {
    /// The identities of the `.vmeta` files under a folder.
    pub(crate) fn of_folder(folder: PathBuf) -> Self {
        let known = OnceLock::new();
        Self(Arc::new(Table { folder, known }))
    }

    /// The path that a name gives: that of its identity, or the name itself, which is a path.
    pub(crate) fn path_of(&self, name: &str) -> Result<AssetPath, IdentityError> {
        match IdentityName::parse(name) {
            None => Ok(AssetPath::new(name)),
            Some(identity) => self.table().path_of(&identity?),
        }
    }

    fn table(&self) -> &AssetIdentities {
        self.0.known.get_or_init(|| {
            let folder = &self.0.folder;
            let table = AssetIdentities::scan(folder).unwrap_or_else(|error| {
                let folder = folder.display();
                log::error!("The identities of the assets under '{folder}' are not read: {error}");
                AssetIdentities::default()
            });
            for (guid, names) in table.shared() {
                let names = names.join(", ");
                log::error!("The GUID {guid} is that of several assets: {names}");
            }
            table
        })
    }

    /// Whether the two are one table.
    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl From<AssetIdentities> for SharedIdentities {
    fn from(table: AssetIdentities) -> Self {
        let (folder, known) = (PathBuf::new(), OnceLock::from(table));
        Self(Arc::new(Table { folder, known }))
    }
}

impl fmt::Debug for SharedIdentities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.0.known.get().map(AssetIdentities::len);
        f.debug_tuple("SharedIdentities").field(&count).finish()
    }
}
