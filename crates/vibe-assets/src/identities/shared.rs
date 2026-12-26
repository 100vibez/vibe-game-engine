//! The table of the identities that an asset root and its copies share.

use std::collections::HashSet;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};

use crate::{AssetGuid, AssetPath, IdentityError, IdentityName};

use super::AssetIdentities;

/// The table of a root. A game has it read by a thread from its start on ([`Self::read_ahead`]).
/// Without that it is made when the first name with an identity is asked for.
#[derive(Clone, Default)]
pub(crate) struct SharedIdentities(Arc<Table>);

struct Table {
    /// The folder that is scanned. `None` for a table that was given, such as that of a pack.
    folder: Option<PathBuf>,
    /// The table that counts now. It is replaced as a whole ([`SharedIdentities::renew`]).
    known: RwLock<Known>,
    /// The assets whose old path a message has named.
    told: Mutex<HashSet<AssetGuid>>,
}

/// A table that is read when it is asked for.
type Known = Arc<OnceLock<AssetIdentities>>;

/// The working directory.
impl Default for Table {
    fn default() -> Self {
        Self {
            folder: Some(PathBuf::new()),
            known: RwLock::default(),
            told: Mutex::default(),
        }
    }
}

impl SharedIdentities {
    /// The identities of the `.vmeta` files under a folder.
    pub(crate) fn of_folder(folder: PathBuf) -> Self {
        Self(Arc::new(Table {
            folder: Some(folder),
            ..Table::default()
        }))
    }

    /// The path that a name gives: that of its identity, or the name itself, which is a path.
    pub(crate) fn path_of(&self, name: &str) -> Result<AssetPath, IdentityError> {
        match IdentityName::parse(name) {
            None => Ok(AssetPath::new(name)),
            Some(identity) => {
                let identity = identity?;
                let path = self.with_table(|table| table.path_of(&identity))?;
                self.compare_hint(&identity, &path);
                Ok(path)
            }
        }
    }

    /// Reads the table on a thread of its own. Who asks for an identity before it is read waits
    /// for it. Where no thread can be made, the first name reads it, and so for the working
    /// directory: no game named it, and it can be the root of the disk.
    pub(crate) fn read_ahead(&self) {
        let has_folder = matches!(&self.0.folder, Some(folder) if !folder.as_os_str().is_empty());
        if self.known().get().is_some() || !has_folder {
            return;
        }
        let table = self.clone();
        let thread = std::thread::Builder::new().name("asset identities".to_owned());
        if let Err(error) = thread.spawn(move || table.with_table(AssetIdentities::len)) {
            log::debug!("No thread reads the identities of the assets: {error}");
        }
    }

    /// Says once for each asset that a name was written when the asset had another path. The
    /// asset is found, so this is no warning.
    fn compare_hint(&self, identity: &IdentityName, path: &AssetPath) {
        let Some(hint) = identity
            .hint
            .as_deref()
            .filter(|hint| *hint != path.as_str())
        else {
            return;
        };
        let told = self.0.told.lock();
        if told
            .unwrap_or_else(PoisonError::into_inner)
            .insert(identity.guid)
        {
            let (guid, path) = (identity.guid, path.as_str());
            log::info!("The asset {guid} is '{path}' now. A name of it still says '{hint}'");
        }
    }

    /// How many assets a message has named for their old path.
    #[cfg(test)]
    pub(crate) fn told(&self) -> usize {
        let told = self.0.told.lock();
        told.unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Calls `with` with the table, which is read first when nobody asked for it before.
    fn with_table<R>(&self, with: impl FnOnce(&AssetIdentities) -> R) -> R {
        let known = self.known();
        with(known.get_or_init(|| {
            let table = self.scan().unwrap_or_else(|error| {
                log::error!("The identities of the assets are not read: {error}");
                None
            });
            let table = table.unwrap_or_default();
            tell_shared(&table, &AssetIdentities::default());
            table
        }))
    }

    fn known(&self) -> Known {
        let known = self.0.known.read();
        Arc::clone(&known.unwrap_or_else(PoisonError::into_inner))
    }

    /// Reads the `.vmeta` files as they are now, and leaves the table as it is. `None` for a
    /// table that does not come from files.
    pub(crate) fn scan(&self) -> io::Result<Option<AssetIdentities>> {
        let Some(folder) = &self.0.folder else {
            return Ok(None);
        };
        let scanned = AssetIdentities::scan(folder);
        let named = |error: io::Error| {
            let folder = folder.display();
            io::Error::new(error.kind(), format!("'{folder}': {error}"))
        };
        scanned.map(Some).map_err(named)
    }

    /// Puts another table in place of this one, for all who share it. Says whether it is another.
    pub(crate) fn renew(&self, table: AssetIdentities) -> bool {
        let known = self.known();
        if known.get() == Some(&table) {
            return false;
        }
        let nothing = AssetIdentities::default();
        tell_shared(&table, known.get().unwrap_or(&nothing));
        let mut known = self.0.known.write().unwrap_or_else(PoisonError::into_inner);
        *known = Arc::new(OnceLock::from(table));
        true
    }

    /// Whether the two are one table.
    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl From<AssetIdentities> for SharedIdentities {
    fn from(table: AssetIdentities) -> Self {
        Self(Arc::new(Table {
            folder: None,
            known: RwLock::new(Arc::new(OnceLock::from(table))),
            told: Mutex::default(),
        }))
    }
}

impl fmt::Debug for SharedIdentities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.known().get().map(AssetIdentities::len);
        f.debug_tuple("SharedIdentities").field(&count).finish()
    }
}

/// Says which identities several assets have, but for those that had them `before` too.
fn tell_shared(table: &AssetIdentities, before: &AssetIdentities) {
    let is_known = |shared: &(AssetGuid, &[String])| before.shared().any(|other| other == *shared);
    for (guid, names) in table.shared().filter(|shared| !is_known(shared)) {
        let names = names.join(", ");
        log::error!("The GUID {guid} is that of several assets: {names}");
    }
}

#[cfg(test)]
mod tests;
