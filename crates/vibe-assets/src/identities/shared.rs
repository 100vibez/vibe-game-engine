//! The table of the identities that an asset root and its copies share.

use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::{AssetGuid, AssetPath, IdentityError, IdentityName};

use super::AssetIdentities;

/// The table of a root. A game has it read by a thread from its start on ([`Self::read_ahead`]).
/// Without that it is made when the first name with an identity is asked for.
#[derive(Clone, Default)]
pub(crate) struct SharedIdentities(Arc<Table>);

#[derive(Default)]
struct Table {
    /// The folder that is scanned.
    folder: PathBuf,
    known: OnceLock<AssetIdentities>,
    /// The assets whose old path a warning has named.
    warned: Mutex<HashSet<AssetGuid>>,
}

impl SharedIdentities {
    /// The identities of the `.vmeta` files under a folder.
    pub(crate) fn of_folder(folder: PathBuf) -> Self {
        Self(Arc::new(Table {
            folder,
            ..Table::default()
        }))
    }

    /// The path that a name gives: that of its identity, or the name itself, which is a path.
    pub(crate) fn path_of(&self, name: &str) -> Result<AssetPath, IdentityError> {
        match IdentityName::parse(name) {
            None => Ok(AssetPath::new(name)),
            Some(identity) => {
                let identity = identity?;
                let path = self.table().path_of(&identity)?;
                self.compare_hint(&identity, &path);
                Ok(path)
            }
        }
    }

    /// Reads the table on a thread of its own. Who asks for an identity before it is read waits
    /// for it. Where no thread can be made, the first name reads it, and so for the working
    /// directory: no game named it, and it can be the root of the disk.
    pub(crate) fn read_ahead(&self) {
        if self.0.known.get().is_some() || self.0.folder.as_os_str().is_empty() {
            return;
        }
        let table = self.clone();
        let thread = std::thread::Builder::new().name("asset identities".to_owned());
        if let Err(error) = thread.spawn(move || table.table().len()) {
            log::debug!("No thread reads the identities of the assets: {error}");
        }
    }

    /// Says once for each asset that a name was written when the asset had another path.
    fn compare_hint(&self, identity: &IdentityName, path: &AssetPath) {
        let Some(hint) = identity
            .hint
            .as_deref()
            .filter(|hint| *hint != path.as_str())
        else {
            return;
        };
        let warned = self.0.warned.lock();
        if warned
            .unwrap_or_else(PoisonError::into_inner)
            .insert(identity.guid)
        {
            let (guid, path) = (identity.guid, path.as_str());
            log::warn!("The asset {guid} is '{path}' now. A name of it still says '{hint}'");
        }
    }

    /// How many assets a warning has named for their old path.
    #[cfg(test)]
    pub(crate) fn warnings(&self) -> usize {
        let warned = self.0.warned.lock();
        warned.unwrap_or_else(PoisonError::into_inner).len()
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
        Self(Arc::new(Table {
            known: OnceLock::from(table),
            ..Table::default()
        }))
    }
}

impl fmt::Debug for SharedIdentities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.0.known.get().map(AssetIdentities::len);
        f.debug_tuple("SharedIdentities").field(&count).finish()
    }
}
