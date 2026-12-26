//! Finds the `.vmeta` files under a folder.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::{AssetGuid, VMeta, VMETA_EXTENSION};

/// The file by which a program marks a folder as its cache (<https://bford.info/cachedir/>).
const CACHE: &str = "CACHEDIR.TAG";

/// Calls `found` with the identity and the name of each asset under `folder` that has a
/// `.vmeta`. The names are relative to the folder, with `/` between their parts.
///
/// Folders whose name begins with a dot are left out: the editor keeps caches in them. So are
/// folders with the file [`CACHE`]: that of Cargo can have 100,000 files. A link to a folder is
/// followed, and each folder is read once. A folder inside that cannot be read is left out, with a
/// warning. Folders are read in the order of their names, so that a folder that is also reached
/// through a link has the same name on every computer.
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
    let mut seen = HashSet::from([fs::canonicalize(start)?]);
    let mut folders = vec![(start.to_owned(), String::new())];
    while let Some((folder, name)) = folders.pop() {
        if folder.join(CACHE).exists() {
            if name.is_empty() {
                let folder = folder.display();
                log::warn!("No asset has an identity: the asset root '{folder}' has a {CACHE}");
            }
            continue;
        }
        for entry in entries_of(&folder) {
            let file = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if let Some(asset) = asset_of(&file).filter(|_| !is_folder(&entry, &path)) {
                read(&path, &mut |guid| found(guid, format!("{name}{asset}")));
                continue;
            }
            let mut is_new = || fs::canonicalize(&path).is_ok_and(|real| seen.insert(real));
            if !file.starts_with('.') && is_folder(&entry, &path) && is_new() {
                folders.push((path, format!("{name}{file}/")));
            }
        }
    }
    Ok(())
}

/// The entries of a folder in the order of their names.
fn entries_of(folder: &Path) -> Vec<fs::DirEntry> {
    let entries = fs::read_dir(folder).and_then(Iterator::collect::<io::Result<Vec<_>>>);
    let mut entries = entries.unwrap_or_else(|error| {
        let folder = folder.display();
        log::warn!("The identities of the assets in '{folder}' are not read: {error}");
        Vec::new()
    });
    entries.sort_by_key(fs::DirEntry::file_name);
    entries
}

/// Whether an entry is a folder, or a link to one.
fn is_folder(entry: &fs::DirEntry, path: &PathBuf) -> bool {
    entry.file_type().is_ok_and(|kind| {
        kind.is_dir() || (kind.is_symlink() && fs::metadata(path).is_ok_and(|to| to.is_dir()))
    })
}

/// The name of the asset that a `.vmeta` file lies beside.
fn asset_of(file: &str) -> Option<&str> {
    file.strip_suffix(VMETA_EXTENSION)?
        .strip_suffix('.')
        .filter(|asset| !asset.is_empty())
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
