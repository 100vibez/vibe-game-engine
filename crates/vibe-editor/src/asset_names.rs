//! The names of the assets of a scene as the editor writes them: with the identity of the asset
//! and the path that it has now (REQ-EDITOR-299, ADR-0189).

mod convert;
mod in_text;

use std::collections::BTreeMap;
use std::path::PathBuf;

use vibe_assets::{
    vmeta_path_for, AssetGuid, AssetPath, AssetRoot, AssetType, AssetTypeId, IdentityError,
    IdentityName, VMeta, VMetaError,
};
use vibe_scene::{ComponentTypes, SceneDocument};

use crate::session::guid_of;

pub use convert::{convert_project, repair_project, Converted, ConvertedScene};
pub(crate) use in_text::with_texts;

/// A name of an asset that stays as it is, since no identity can be written for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptName {
    /// The entity that has it.
    pub entity: String,
    /// The name as the scene has it.
    pub name: String,
    /// Why it stays.
    pub reason: String,
}

/// A name whose identity no file has, and that has the one of the file at its old path now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairedName {
    /// The entity that has it.
    pub entity: String,
    /// The name as the scene had it.
    pub name: String,
    /// The file that it names now, from the folder of the project.
    pub path: String,
}

/// The asset that a name is for.
struct Named {
    identity: IdentityName,
    /// The path that the name was, when it was no identity. The identity has to give this file:
    /// a file that was copied with its `.vmeta` has the identity of the other one.
    path: Option<AssetPath>,
}

impl Named {
    /// The path of the asset as the root knows it, or why the name has no identity.
    fn path_in(&self, root: &AssetRoot) -> Result<AssetPath, String> {
        let path = root.path_of(&self.identity.to_string());
        let path = path.map_err(|error| error.to_string())?;
        if self.path.as_ref().is_some_and(|named| *named != path) {
            let path = path.as_str();
            return Err(format!("its .vmeta has the identity of '{path}'"));
        }
        Ok(path)
    }

    /// Whether the `.vmeta` files can say something else than the root knows: the file is not
    /// where the root has it, or a path has an identity that does not give it. An identity that
    /// no file has is no reason to look: that would read all files at every save.
    fn is_behind(&self, root: &AssetRoot) -> bool {
        match self.path_in(root) {
            Ok(path) => guid_of(root, &path) != Some(self.identity.guid),
            Err(_) => self.path.is_some(),
        }
    }
}

/// What the names of a scene become.
#[derive(Default)]
pub(crate) struct NewNames {
    /// The new name of each name that changes.
    pub(crate) names: BTreeMap<String, String>,
    /// The names that got the identity of the file at their old path.
    pub(crate) repaired: Vec<RepairedName>,
    /// Whether a name whose identity no file has is looked for at its old path. Only a person
    /// can say so: another file can be there now.
    by_old_paths: bool,
    /// The names that stay, by the entity that has them.
    pub(crate) kept: Vec<KeptName>,
    /// The assets that got a `.vmeta`.
    pub(crate) made: Vec<PathBuf>,
    /// Whether the identities of the root are others now, since one was new to it or had moved.
    pub(crate) has_read: bool,
}

impl NewNames {
    /// Finds the new names of the assets of `scene`. A file without a `.vmeta` gets one.
    pub(crate) fn of(scene: &SceneDocument, types: &ComponentTypes, root: &AssetRoot) -> Self {
        Self::default().find(scene, types, root)
    }

    /// The same, and a name whose identity no file has gets that of the file at its old path.
    pub(crate) fn by_old_paths(
        scene: &SceneDocument,
        types: &ComponentTypes,
        root: &AssetRoot,
    ) -> Self {
        let new = Self {
            by_old_paths: true,
            ..Self::default()
        };
        new.find(scene, types, root)
    }

    fn find(mut self, scene: &SceneDocument, types: &ComponentTypes, root: &AssetRoot) -> Self {
        let mut scene = scene.clone();
        let mut users: BTreeMap<String, Vec<String>> = BTreeMap::new();
        scene.visit_asset_names(types, &mut |found| {
            let users = users.entry(found.name.clone()).or_default();
            users.push(found.entity.to_owned());
        });
        let identities: Vec<_> = users
            .into_iter()
            .map(|(name, users)| (self.asset_of(&name, root), name, users))
            .collect();
        // Those that were made now are read too, and so is what moved since the last look.
        let mut found = identities
            .iter()
            .filter_map(|(named, ..)| named.as_ref().ok());
        if found.any(|named| named.is_behind(root)) {
            self.has_read = read_again(root);
        }
        for (named, name, users) in identities {
            self.decide(root, named, (name, users));
        }
        self
    }

    /// The asset that `name` names, or why it has no identity.
    fn asset_of(&mut self, name: &str, root: &AssetRoot) -> Result<Named, String> {
        if let Some(identity) = IdentityName::parse(name) {
            let identity = identity.map_err(|error| error.to_string())?;
            let is_lost = self.by_old_paths
                && matches!(root.path_of(name), Err(IdentityError::Unknown { .. }));
            return match &identity.hint {
                Some(old) if is_lost => self
                    .asset_at(old, root)
                    .map_err(|error| format!("no file has its identity, and at '{old}' {error}")),
                _ => Ok(Named {
                    identity,
                    path: None,
                }),
            };
        }
        self.asset_at(name, root)
    }

    /// The asset at a path, or why it has no identity.
    fn asset_at(&mut self, path: &str, root: &AssetRoot) -> Result<Named, String> {
        let path = AssetPath::new(path);
        let file = path.to_path_buf(root.folder());
        if !file.is_file() {
            return Err("there is no such file".to_owned());
        }
        let outside = path.is_absolute() || path.as_str().split('/').any(|part| part == "..");
        if outside {
            return Err("the file is outside of the project".to_owned());
        }
        let guid = self.guid_of(file, &path);
        let guid = guid.map_err(|error| error.to_string())?;
        Ok(Named {
            identity: IdentityName::new(guid),
            path: Some(path),
        })
    }

    /// The GUID of the `.vmeta` beside `file`, which is made when there is none.
    fn guid_of(&mut self, file: PathBuf, path: &AssetPath) -> Result<AssetGuid, VMetaError> {
        let beside = vmeta_path_for(&file);
        if beside.exists() {
            return Ok(VMeta::load(beside)?.guid);
        }
        let kind = AssetTypeId::from(AssetType::from_path(path));
        let metadata = VMeta::generate(kind);
        metadata.save(beside)?;
        self.made.push(file);
        Ok(metadata.guid)
    }

    /// Writes down what becomes of `name`. An identity is written only when it gives the asset:
    /// one that several files have, or that is in a folder the engine does not look into, would
    /// name nothing.
    fn decide(
        &mut self,
        root: &AssetRoot,
        named: Result<Named, String>,
        (name, users): (String, Vec<String>),
    ) {
        let found = named.and_then(|named| {
            let path = named.path_in(root)?;
            Ok(named.identity.with_hint(path.as_str()))
        });
        match found {
            Ok(identity) => {
                let new = identity.to_string();
                let old = IdentityName::parse(&name).and_then(Result::ok);
                if old.is_some_and(|old| old.guid != identity.guid) {
                    let path = identity.hint.unwrap_or_default();
                    self.repaired
                        .extend(users.into_iter().map(|entity| RepairedName {
                            entity,
                            name: name.clone(),
                            path: path.clone(),
                        }));
                }
                if new != name {
                    self.names.insert(name, new);
                }
            }
            Err(reason) => self.kept.extend(users.into_iter().map(|entity| KeptName {
                entity,
                name: name.clone(),
                reason: reason.clone(),
            })),
        }
    }

    /// Writes the new names into `scene`.
    pub(crate) fn write_into(&self, scene: &mut SceneDocument, types: &ComponentTypes) {
        scene.visit_asset_names(types, &mut |found| {
            if let Some(new) = self.names.get(found.name) {
                found.name.clone_from(new);
            }
        });
    }
}

/// Has `root` and its copies know the `.vmeta` files as they are now. Says whether that is
/// another table than before.
pub(crate) fn read_again(root: &AssetRoot) -> bool {
    match root.scan_identities() {
        Ok(Some(identities)) => root.renew_identities(identities),
        Ok(None) => false,
        Err(error) => {
            log::warn!("The identities of the assets stay as they were: {error}");
            false
        }
    }
}
