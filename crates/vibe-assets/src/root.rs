//! The folder that the paths of assets are read against.

use std::path::{Path, PathBuf};

use crate::AssetPath;

/// The asset root: the folder that the path of an asset is read against (REQ-ASSET-001).
///
/// A game names it before its first frame. Without it, and by default, the root is the
/// working directory of the process.
///
/// ```
/// use vibe_assets::AssetRoot;
///
/// let root = AssetRoot::new("/games/chess/assets");
/// assert_eq!(root.file_of("models//king.glb"), "/games/chess/assets/models/king.glb");
/// assert_eq!(AssetRoot::default().file_of("./models/king.glb"), "models/king.glb");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AssetRoot {
    folder: PathBuf,
}
vibe_core::resource!(AssetRoot);

impl AssetRoot {
    /// A root at a folder. A relative folder is itself read against the working directory.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    /// The folder. It is empty for the working directory.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The file that a path of an asset names, as text for the file system.
    ///
    /// The path is brought to its one spelling first (see [`AssetPath`]). An absolute path is
    /// given as it is. Parts of the root that are not valid UTF-8 are replaced.
    #[must_use]
    pub fn file_of(&self, path: &str) -> String {
        let path = AssetPath::new(path);
        if self.folder.as_os_str().is_empty() {
            return path.as_str().to_owned();
        }
        path.to_path_buf(&self.folder)
            .to_string_lossy()
            .into_owned()
    }
}
