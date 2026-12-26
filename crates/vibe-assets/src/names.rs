//! The table from the name of an asset to its handle.

use std::collections::HashMap;

use crate::identities::SharedIdentities;
use crate::{AssetGuid, AssetId, AssetPath, AssetRoot, Handle, IdentityError, IdentityName};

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
    /// The handles that were asked for by an identity, with it.
    guids: HashMap<AssetId, AssetGuid>,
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
        let guid = match IdentityName::parse(name) {
            Some(Ok(identity)) => Some(identity.guid),
            _ => None,
        };
        let (name, problem) = match self.identities.path_of(name) {
            Ok(path) => (path, None),
            Err(problem) => (AssetPath::new(name), Some(problem)),
        };
        let id = self.ids.get(&name).copied().unwrap_or_else(|| {
            let id = AssetId::generate();
            self.problems.extend(problem.map(|problem| (id, problem)));
            self.ids.insert(name.clone(), id);
            self.names.insert(id, name);
            id
        });
        if let Some(guid) = guid {
            self.guids.insert(id, guid);
        }
        Handle::new(id)
    }

    /// Gives the handles that were asked for by an identity the paths that their assets have
    /// now, after the identities of the root were renewed ([`AssetRoot::renew_identities`]).
    /// Returns these handles: those whose asset has moved, and those whose identity gave no
    /// asset before.
    ///
    /// A handle whose identity gives no asset any more keeps its path. When the new path has a
    /// handle already, both have it from now on, and a name gives the one that was there.
    pub fn follow_identities(&mut self) -> Vec<AssetId> {
        let mut moved = Vec::new();
        for (id, guid) in &self.guids {
            let name = IdentityName::new(*guid).to_string();
            let Ok(path) = self.identities.path_of(&name) else {
                continue;
            };
            if self.problems.contains_key(id) || self.names.get(id) != Some(&path) {
                moved.push((*id, path));
            }
        }
        // All leave their old names first: two assets can have changed places.
        for (id, _) in &moved {
            self.problems.remove(id);
            let name = self.names.remove(id);
            if let Some(name) = name.filter(|name| self.ids.get(name) == Some(id)) {
                self.ids.remove(&name);
            }
        }
        for (id, path) in &moved {
            self.names.insert(*id, path.clone());
            self.ids.entry(path.clone()).or_insert(*id);
        }
        moved.into_iter().map(|(id, _)| id).collect()
    }

    /// The handles that have the path that a name gives: the one that the name gives, and
    /// others that came to the path with their asset ([`AssetNames::follow_identities`]).
    #[must_use]
    pub fn all_of(&self, name: &str) -> Vec<AssetId> {
        let path = self.path_of(name);
        let named = self.names.iter().filter(|(_, other)| **other == path);
        named.map(|(id, _)| *id).collect()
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
