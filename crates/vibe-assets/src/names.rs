//! The table from the name of an asset to its handle.

use std::collections::HashMap;

use crate::identities::SharedIdentities;
use crate::{AssetId, AssetPath, AssetRoot, Handle, IdentityError};

/// The names of the assets of a game, each with its handle.
///
/// One name has one handle while the program runs, whoever asks and however the name is
/// spelled (see [`AssetPath`]). The table knows a name from the first time it is asked for;
/// whether the file exists plays no part.
///
/// A name with an identity ([`IdentityName`](crate::IdentityName)) has the handle of the path of
/// its asset, by the identities of the root of [`AssetNames::use_identities_of`]. One that gives
/// no asset has a handle of its own, and [`AssetNames::file_of`] says why.
///
/// ```
/// use vibe_assets::{AssetNames, Handle, Texture};
///
/// let mut names = AssetNames::default();
/// let wood: Handle<Texture> = names.handle("textures/wood.png");
/// assert_eq!(names.handle::<Texture>("./textures//wood.png"), wood);
/// assert_ne!(names.handle::<Texture>("textures/stone.png"), wood);
/// assert_eq!(names.name_of(wood.id()).map(|name| name.as_str()), Some("textures/wood.png"));
/// ```
#[derive(Debug, Default)]
pub struct AssetNames {
    ids: HashMap<AssetPath, AssetId>,
    names: HashMap<AssetId, AssetPath>,
    identities: SharedIdentities,
    problems: HashMap<AssetId, IdentityError>,
}
vibe_core::resource!(AssetNames);

/// A handle for which there is no file to read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("asset '{name}': {reason}")]
pub struct NoFile {
    /// The name of the asset, for a message.
    pub name: String,
    /// Why there is no file.
    pub reason: String,
}

impl AssetNames {
    /// Finds the assets of identities as `root` does from now on.
    pub fn use_identities_of(&mut self, root: &AssetRoot) {
        self.identities = root.identities().clone();
    }

    /// Whether the table finds the assets of identities as `root` does.
    #[must_use]
    pub fn uses_identities_of(&self, root: &AssetRoot) -> bool {
        self.identities.is(root.identities())
    }

    /// The path that a name gives, as [`AssetRoot::path_of`] gives it. A name with an identity
    /// that gives no asset is given back as it is, without its hint.
    #[must_use]
    pub fn path_of(&self, name: &str) -> AssetPath {
        let path = self.identities.path_of(name);
        path.unwrap_or_else(|_| AssetPath::new(name))
    }

    /// Why the name of a handle gives no asset, for a name with an identity.
    #[must_use]
    pub(crate) fn problem_of(&self, id: AssetId) -> Option<&IdentityError> {
        self.problems.get(&id)
    }

    /// The handle of a name. A name that is new to the table gets a new handle.
    pub fn handle<T>(&mut self, name: &str) -> Handle<T> {
        let (name, problem) = match self.identities.path_of(name) {
            Ok(path) => (path, None),
            Err(problem) => (AssetPath::new(name), Some(problem)),
        };
        if let Some(id) = self.ids.get(&name) {
            return Handle::new(*id);
        }
        let id = AssetId::generate();
        self.problems.extend(problem.map(|problem| (id, problem)));
        self.ids.insert(name.clone(), id);
        self.names.insert(id, name);
        Handle::new(id)
    }

    /// The handle of a name, if the table knows the name.
    #[must_use]
    pub fn find<T>(&self, name: &str) -> Option<Handle<T>> {
        let id = self.ids.get(&self.path_of(name))?;
        Some(Handle::new(*id))
    }

    /// The name that a handle was made for.
    #[must_use]
    pub fn name_of(&self, id: AssetId) -> Option<&AssetPath> {
        self.names.get(&id)
    }

    /// The file under `root` that a handle was made for.
    ///
    /// # Errors
    ///
    /// When the handle has no name, and for a name with an identity that gives no asset.
    pub fn file_of(&self, id: AssetId, root: &AssetRoot) -> Result<String, NoFile> {
        let Some(name) = self.name_of(id).map(AssetPath::as_str) else {
            return Err(NoFile {
                name: "without a name".to_owned(),
                reason: "the asset has no name".to_owned(),
            });
        };
        match self.problem_of(id) {
            Some(problem) => Err(NoFile {
                name: name.to_owned(),
                reason: problem.to_string(),
            }),
            None => Ok(root.file_of(name)),
        }
    }

    /// The number of names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether the table has no name.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}
