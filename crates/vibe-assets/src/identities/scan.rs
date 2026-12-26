//! Finds the `.vmeta` files under a folder.

use std::path::Path;
use std::{fs, io};

use crate::asset_folders::{each_file, Met};
use crate::{AssetGuid, VMeta, VMETA_EXTENSION};

/// Calls `found` with the identity and the name of each asset under `folder` that has a
/// `.vmeta`. The names are relative to the folder, with `/` between their parts.
///
/// [`each_file`] has the rule for what is read. A folder inside that cannot be read is left out,
/// with a warning.
pub(super) fn each_identity(
    folder: &Path,
    found: &mut dyn FnMut(AssetGuid, String),
) -> io::Result<()> {
    // An empty root is the working directory.
    let start = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    fs::read_dir(start)?;
    each_file(&[start.to_owned()], true, &mut |met| match met {
        Met::File { path, name } => {
            if let Some(asset) = asset_of(name) {
                read(path, &mut |guid| found(guid, asset.to_owned()));
            }
        }
        Met::Problem { folder, error } => {
            let folder = folder.display();
            log::warn!("No asset in '{folder}' has an identity: {error}");
        }
    });
    Ok(())
}

/// The name of the asset that a `.vmeta` file lies beside.
fn asset_of(name: &str) -> Option<&str> {
    let asset = name.strip_suffix(VMETA_EXTENSION)?.strip_suffix('.')?;
    let has_name = !asset.is_empty() && !asset.ends_with('/');
    has_name.then_some(asset)
}

fn read(file: &Path, found: &mut dyn FnMut(AssetGuid)) {
    match VMeta::load(file) {
        Ok(metadata) => found(metadata.guid),
        Err(error) => log::warn!(
            "The asset beside '{}' has no identity: {error}",
            file.display()
        ),
    }
}
