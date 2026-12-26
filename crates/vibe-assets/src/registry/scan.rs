//! Fills the registry from the files of a project.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{AssetRegistry, AssetRegistryEntry, RegistryError};
use crate::asset_folders::{each_file, Met};
use crate::path::{AssetType, AssetTypeId};
use crate::vmeta::load_or_create_vmeta;
use crate::{AssetGuid, AssetPath, VMETA_EXTENSION};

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
        let path = path.as_ref();
        let scan = self.scan_files(path, &[path.to_owned()], recursive);
        scan.problems.into_iter().next().map_or(Ok(()), Err)
    }

    /// Makes the registry hold the assets under `folders`, the content folders of the project in
    /// the folder `project`, and nothing else: the entry of a file that is gone goes. The paths
    /// are against `project`, as an [`AssetRoot`](crate::AssetRoot) there has them, such as
    /// `Content/Textures/wood.png`.
    /// Gives everything that was wrong. An asset with a problem has no entry,
    /// and the others have theirs.
    pub fn scan_folders(&mut self, project: &Path, folders: &[PathBuf]) -> Vec<RegistryError> {
        let scan = self.scan_files(project, folders, true);
        self.entries.retain(|guid, _| scan.seen.contains_key(guid));
        // Made again: when two assets change names, one takes the old path of the other.
        let entries = self.entries.values();
        self.path_to_guid = entries
            .map(|entry| (entry.source_path.clone(), entry.guid))
            .collect();
        scan.problems
    }

    /// Reads the files in the order of their names, so that two assets with one GUID give the
    /// same result on every computer. What is read is the same as for an asset root.
    fn scan_files(&mut self, root: &Path, folders: &[PathBuf], recursive: bool) -> Scan {
        let mut scan = Scan::default();
        each_file(folders, recursive, &mut |met| match met {
            Met::File { path, .. } => self.scan_file(root, path, &mut scan),
            Met::Problem { folder, error } => scan.problems.push(RegistryError::IoError {
                path: folder.to_owned(),
                source: error,
            }),
        });
        scan
    }

    fn scan_file(&mut self, root: &Path, file: &Path, scan: &mut Scan) {
        let ending = file.extension().and_then(|ending| ending.to_str());
        let kind = ending.map_or(AssetType::Unknown, AssetType::from_extension);
        if kind == AssetType::Unknown || ending == Some(VMETA_EXTENSION) {
            return;
        }
        let kind = AssetTypeId::from(kind);
        let guid = match load_or_create_vmeta(file, kind) {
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
        let name = file.strip_prefix(root).unwrap_or(file).to_string_lossy();
        let name = AssetPath::new(name.as_ref());
        self.insert(AssetRegistryEntry::new(guid, name.as_str(), kind));
    }
}
