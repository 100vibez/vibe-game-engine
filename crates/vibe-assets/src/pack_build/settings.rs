//! What a pack carries from the `.vmeta` files beside its assets: the settings that change how
//! an asset is loaded (REQ-RND-038, REQ-RND-041), and the identities (REQ-ASSET-014).

use std::io;

use crate::{
    vmeta_path_for, AssetIdentities, AssetPath, AssetReader, AssetRoot, PictureSettings, VMeta,
};

use super::AssetPackError;

/// What the `.vmeta` files beside the assets of a build give to the pack.
#[derive(Default)]
pub(super) struct Metadata {
    /// The names of the `.vmeta` files that change how the engine loads the asset. The other
    /// `.vmeta` files are for the tools, and no pack has them.
    pub settings: Vec<AssetPath>,
    /// The identities of the assets.
    pub identities: AssetIdentities,
}

/// Reads the `.vmeta` beside each of the assets `names`, and for their identities only those
/// beside `scenes`.
pub(super) fn metadata_of(
    root: &AssetRoot,
    reader: &AssetReader,
    names: &[AssetPath],
    scenes: &[String],
) -> Result<Metadata, AssetPackError> {
    let mut found = Metadata::default();
    let scenes = scenes
        .iter()
        .map(|name| (AssetPath::new(name.as_str()), false));
    let names = names.iter().map(|name| (name.clone(), true));
    for (name, is_packed) in names.chain(scenes) {
        let file = root.file_of(name.as_str());
        let settings_name = vmeta_path_for(name.as_str());
        let settings_name = AssetPath::new(settings_name.to_string_lossy());
        let metadata = VMeta::beside(reader, &file).map_err(|error| AssetPackError::Asset {
            name: settings_name.as_str().to_owned(),
            file: vmeta_path_for(&file).to_string_lossy().into_owned(),
            error: io::Error::new(io::ErrorKind::InvalidData, error),
        })?;
        let Some(metadata) = metadata else {
            continue;
        };
        found.identities.add(metadata.guid, name.as_str());
        let changes = metadata.import.picture() != PictureSettings::default()
            || metadata.import.lod_sizes.is_some();
        if is_packed && changes {
            found.settings.push(settings_name);
        }
    }
    let shared = found.identities.shared().next();
    match shared.map(|(guid, names)| (guid, names.to_vec())) {
        Some((guid, names)) => Err(crate::IdentityError::Several { guid, names }.into()),
        None => Ok(found),
    }
}
