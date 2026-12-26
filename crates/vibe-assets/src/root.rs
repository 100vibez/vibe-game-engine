//! The folder that the paths of assets are read against.

use std::io;
use std::path::{Path, PathBuf};

use crate::identities::SharedIdentities;
use crate::{AssetIdentities, AssetPath, IdentityError};

/// The asset root: the folder that the path of an asset is read against (REQ-ASSET-001).
///
/// A game names it before its first frame. Without it, and by default, the root is the
/// working directory of the process.
///
/// The root also finds the asset of a name with an identity
/// ([`IdentityName`](crate::IdentityName)). It reads the `.vmeta` files under its folder once,
/// for itself and its copies: on a thread after [`AssetRoot::read_identities`], as the engine
/// does at the start of a game, or else when the first such name is asked for. It follows a
/// change of the files when it is told to ([`AssetRoot::renew_identities`]).
///
/// ```
/// use vibe_assets::AssetRoot;
///
/// let root = AssetRoot::new("/games/chess/assets");
/// assert_eq!(root.file_of("models//king.glb"), "/games/chess/assets/models/king.glb");
/// assert_eq!(AssetRoot::default().file_of("./models/king.glb"), "models/king.glb");
/// ```
#[derive(Clone, Debug, Default)]
pub struct AssetRoot {
    folder: PathBuf,
    identities: SharedIdentities,
}
vibe_core::resource!(AssetRoot);

/// Two roots are equal when they are at the same folder.
impl PartialEq for AssetRoot {
    fn eq(&self, other: &Self) -> bool {
        self.folder == other.folder
    }
}

impl Eq for AssetRoot {}

impl AssetRoot {
    /// A root at a folder. A relative folder is itself read against the working directory.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        let folder = folder.into();
        let identities = SharedIdentities::of_folder(folder.clone());
        Self { folder, identities }
    }

    /// The same root with the given identities, such as those of a pack, in place of those of
    /// the `.vmeta` files under its folder.
    #[must_use]
    pub fn with_identities(mut self, identities: AssetIdentities) -> Self {
        self.identities = identities.into();
        self
    }

    /// The path that a name gives, against the root: that of the asset with the identity of the
    /// name, or the name itself in its one spelling when it is a path.
    ///
    /// # Errors
    ///
    /// When no asset has the identity, or several have it.
    pub fn path_of(&self, name: &str) -> Result<AssetPath, IdentityError> {
        self.identities.path_of(name)
    }

    /// Reads the identities of the assets on a thread of its own, so that no frame has to. Who
    /// asks for an identity before they are read waits for the thread. For a root without a
    /// folder, the working directory, nothing is read until an identity is asked for.
    pub fn read_identities(&self) {
        self.identities.read_ahead();
    }

    /// Reads the identities of the assets as the `.vmeta` files are now, for
    /// [`AssetRoot::renew_identities`]. The root stays as it is. Any thread can call it. `None`
    /// for a root whose identities do not come from files, such as that of a pack.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read.
    pub fn scan_identities(&self) -> io::Result<Option<AssetIdentities>> {
        self.identities.scan()
    }

    /// Puts `identities` in place of those that the root knows, for itself, its copies, and the
    /// table of names that finds identities as it does. The handles of that table follow with
    /// [`AssetNames::follow_identities`](crate::AssetNames::follow_identities).
    ///
    /// Returns `false` when they are those that the root knows, and nothing changes.
    pub fn renew_identities(&self, identities: AssetIdentities) -> bool {
        self.identities.renew(identities)
    }

    pub(crate) fn identities(&self) -> &SharedIdentities {
        &self.identities
    }

    /// The folder. It is empty for the working directory.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The file that a name of an asset names, as text for the file system. A name with an
    /// identity that gives no asset ([`AssetRoot::path_of`]) gives a file that is not there.
    ///
    /// The path is brought to its one spelling first (see [`AssetPath`]). An absolute path is
    /// given as it is. Parts of the root that are not valid UTF-8 are replaced.
    #[must_use]
    pub fn file_of(&self, path: &str) -> String {
        let path = self.path_of(path).unwrap_or_else(|_| AssetPath::new(path));
        if self.folder.as_os_str().is_empty() {
            return path.as_str().to_owned();
        }
        path.to_path_buf(&self.folder)
            .to_string_lossy()
            .into_owned()
    }
}
