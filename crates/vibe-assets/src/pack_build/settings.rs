//! The settings that a pack has to carry beside its assets (REQ-RND-038, REQ-RND-041).

use std::io;

use crate::{vmeta_path_for, AssetPath, AssetReader, AssetRoot, ImportSettings, PictureSettings};

use super::AssetPackError;

/// The names of the `.vmeta` files of the assets `names` that change how the engine loads the
/// asset. The other `.vmeta` files are for the tools, and no pack has them.
pub(super) fn names_of_settings(
    root: &AssetRoot,
    reader: &AssetReader,
    names: &[AssetPath],
) -> Result<Vec<AssetPath>, AssetPackError> {
    let mut found = Vec::new();
    for name in names {
        let file = root.file_of(name.as_str());
        let settings_name = vmeta_path_for(name.as_str());
        let settings_name = AssetPath::new(settings_name.to_string_lossy());
        let settings = ImportSettings::beside(reader, &file);
        let settings = settings.map_err(|error| AssetPackError::Asset {
            name: settings_name.as_str().to_owned(),
            file: vmeta_path_for(&file).to_string_lossy().into_owned(),
            error: io::Error::new(io::ErrorKind::InvalidData, error),
        })?;
        if settings.is_some_and(|settings| settings.picture() != PictureSettings::default()) {
            found.push(settings_name);
        }
    }
    Ok(found)
}
