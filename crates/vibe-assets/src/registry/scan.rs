//! Fills the registry from the files of a project.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::{AssetRegistry, AssetRegistryEntry, RegistryError};
use crate::path::{AssetType, AssetTypeId};
use crate::vmeta::load_or_create_with_source;
use crate::{AssetGuid, VMETA_EXTENSION};

/// What a scan has met.
#[derive(Default)]
struct Scan {
    /// The assets, each with the path of its file for the messages.
    seen: HashMap<AssetGuid, PathBuf>,
    problems: Vec<RegistryError>,
}

impl AssetRegistry {
    /// Scan a directory for assets and update the registry.
    ///
    /// This will:
    /// - Discover all asset files in the directory
    /// - Read existing `.vmeta` files unchanged or create them with paths relative to `path`
    /// - Add or update entries in the registry
    ///
    /// Entries of other files stay; see [`Self::scan_folders`].
    ///
    /// # Arguments
    ///
    /// * `path` - The directory to scan
    /// * `recursive` - Whether to scan subdirectories
    ///
    /// # Errors
    ///
    /// The first problem: a folder or a `.vmeta` that cannot be read or written, or two assets
    /// with one GUID. The assets that have no problem are in the registry then too.
    pub fn scan_directory(
        &mut self,
        path: impl AsRef<Path>,
        recursive: bool,
    ) -> Result<(), RegistryError> {
        let mut scan = Scan::default();
        self.scan_folder(path.as_ref(), recursive, &mut scan);
        scan.problems.into_iter().next().map_or(Ok(()), Err)
    }

    /// Makes the registry hold the assets under `folders` and nothing else: the entry of a file
    /// that is gone goes. Gives everything that was wrong. An asset with a problem has no entry,
    /// and the others have theirs.
    pub fn scan_folders(&mut self, folders: &[PathBuf]) -> Vec<RegistryError> {
        let mut scan = Scan::default();
        for folder in folders {
            self.scan_folder(folder, true, &mut scan);
        }
        self.entries.retain(|guid, _| scan.seen.contains_key(guid));
        // Made again: when two assets change names, one takes the old path of the other.
        let entries = self.entries.values();
        self.path_to_guid = entries
            .map(|entry| (entry.source_path.clone(), entry.guid))
            .collect();
        scan.problems
    }

    /// Reads the files in the order of their names, so that two assets with one GUID give the
    /// same result on every computer.
    fn scan_folder(&mut self, base: &Path, recursive: bool, scan: &mut Scan) {
        let mut folders = vec![base.to_owned()];
        while let Some(folder) = folders.pop() {
            let entries = entries_of(&folder).unwrap_or_else(|source| {
                let path = folder;
                scan.problems.push(RegistryError::IoError { path, source });
                Vec::new()
            });
            let (inner, files): (Vec<_>, Vec<_>) =
                entries.into_iter().partition(|(_, is_folder)| *is_folder);
            for (file, _) in files {
                self.scan_file(base, &file, scan);
            }
            let inner = inner.into_iter().filter(|_| recursive);
            folders.extend(inner.map(|(folder, _)| folder));
        }
    }

    fn scan_file(&mut self, base: &Path, file: &Path, scan: &mut Scan) {
        let ending = file.extension().and_then(|ending| ending.to_str());
        let kind = ending.map_or(AssetType::Unknown, AssetType::from_extension);
        if kind == AssetType::Unknown || ending == Some(VMETA_EXTENSION) {
            return;
        }
        let kind = AssetTypeId::from(kind);
        let name = file.strip_prefix(base).unwrap_or(file);
        let name = name.to_string_lossy().replace('\\', "/");
        let guid = match load_or_create_with_source(file, &name, kind) {
            Ok(metadata) => metadata.guid,
            Err(error) => return scan.problems.push(error.into()),
        };
        if let Some(first) = scan.seen.get(&guid) {
            return scan.problems.push(RegistryError::SharedGuid {
                guid,
                first: first.display().to_string(),
                second: file.display().to_string(),
            });
        }
        scan.seen.insert(guid, file.to_owned());
        self.insert(AssetRegistryEntry::new(guid, name, kind));
    }
}

/// The files and folders in a folder, each with whether it is a folder. Hidden ones, whose names
/// begin with a dot, are left out, and so are links. In the order of their names.
fn entries_of(folder: &Path) -> std::io::Result<Vec<(PathBuf, bool)>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let is_hidden = entry.file_name().to_string_lossy().starts_with('.');
        if !is_hidden && (kind.is_dir() || kind.is_file()) {
            entries.push((entry.path(), kind.is_dir()));
        }
    }
    entries.sort();
    Ok(entries)
}
