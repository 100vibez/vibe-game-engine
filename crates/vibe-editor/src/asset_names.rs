//! The names of the assets of a scene as the editor writes them: with the identity of the asset
//! and the path that it has now (REQ-EDITOR-299, ADR-0189).

mod convert;
mod in_text;

use std::collections::BTreeMap;
use std::path::PathBuf;

use vibe_assets::{
    vmeta_path_for, AssetGuid, AssetPath, AssetRoot, AssetType, AssetTypeId, IdentityName, VMeta,
    VMetaError,
};
use vibe_scene::{ComponentTypes, SceneDocument};

pub use convert::{convert_project, Converted, ConvertedScene};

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

/// What the names of a scene become.
#[derive(Default)]
pub(crate) struct NewNames {
    /// The new name of each name that changes.
    pub(crate) names: BTreeMap<String, String>,
    /// The names that stay, by the entity that has them.
    pub(crate) kept: Vec<KeptName>,
    /// The assets that got a `.vmeta`. With one, a root that was made before does not know all
    /// identities.
    pub(crate) made: Vec<PathBuf>,
}

impl NewNames {
    /// Finds the new names of the assets of `scene`. A file without a `.vmeta` gets one.
    pub(crate) fn of(scene: &SceneDocument, types: &ComponentTypes, root: &AssetRoot) -> Self {
        let mut scene = scene.clone();
        let mut users: BTreeMap<String, Vec<String>> = BTreeMap::new();
        scene.visit_asset_names(types, &mut |found| {
            let users = users.entry(found.name.clone()).or_default();
            users.push(found.entity.to_owned());
        });
        let mut new = Self::default();
        let identities: Vec<_> = users
            .into_iter()
            .map(|(name, users)| (new.identity_of(&name, root), name, users))
            .collect();
        // Those that were made now are read too, and so is what moved since the last look.
        let is_known = |identity: &IdentityName| root.path_of(&identity.to_string()).is_ok();
        let all_known = identities
            .iter()
            .all(|(identity, ..)| identity.as_ref().map_or(true, is_known));
        let fresh = AssetRoot::new(root.folder());
        let root = if all_known { root } else { &fresh };
        for (identity, name, users) in identities {
            new.decide(root, identity, (name, users));
        }
        new
    }

    /// The identity of the asset that `name` names, or why it has none.
    fn identity_of(&mut self, name: &str, root: &AssetRoot) -> Result<IdentityName, String> {
        if let Some(identity) = IdentityName::parse(name) {
            return identity.map_err(|error| error.to_string());
        }
        let path = AssetPath::new(name);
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
        Ok(IdentityName { guid, hint: None })
    }

    /// The GUID of the `.vmeta` beside `file`, which is made when there is none.
    fn guid_of(&mut self, file: PathBuf, path: &AssetPath) -> Result<AssetGuid, VMetaError> {
        let beside = vmeta_path_for(&file);
        if beside.exists() {
            return Ok(VMeta::load(beside)?.guid);
        }
        let kind = AssetTypeId::from(AssetType::from_path(path));
        let metadata = VMeta::generate(path.as_str(), kind);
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
        identity: Result<IdentityName, String>,
        (name, users): (String, Vec<String>),
    ) {
        let found = identity.and_then(|identity| {
            let path = root.path_of(&identity.to_string());
            let path = path.map_err(|error| error.to_string())?;
            Ok(IdentityName {
                hint: Some(path.as_str().to_owned()),
                ..identity
            })
        });
        match found {
            Ok(identity) => {
                let new = identity.to_string();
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
