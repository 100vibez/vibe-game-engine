//! What the Assets pane shows, read from the file system: no drawing here.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::companions::companions;
use super::kind::{AssetKind, KindFilter};

/// How deep the scan goes below the content folder. It stops a loop of links.
const MAX_DEPTH: usize = 32;
/// The extension of the files in which the asset registry keeps an asset's id.
const VMETA_EXTENSION: &str = "vmeta";

/// A file or a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    /// The full path.
    pub path: PathBuf,
    /// The file name, with its extension.
    pub name: String,
    /// What it is.
    pub kind: AssetKind,
    /// The length of a file in bytes; for a folder, how many folders and files it shows.
    pub size: u64,
    /// When the file was last changed, if the system says.
    pub modified: Option<SystemTime>,
}

impl Entry {
    fn new(path: PathBuf, kind: AssetKind) -> Self {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        let meta = fs::metadata(&path).ok();
        Self {
            size: meta.as_ref().map_or(0, fs::Metadata::len),
            modified: meta.and_then(|meta| meta.modified().ok()),
            path,
            name,
            kind,
        }
    }

    /// The name the pane shows: without the extension when the kind says what it is.
    pub(super) fn display_name(&self) -> &str {
        if !self.kind.hides_extension() {
            return &self.name;
        }
        match self.name.rfind('.') {
            Some(dot) if dot > 0 => &self.name[..dot],
            _ => &self.name,
        }
    }
}

/// A folder with what it holds, folders and files each sorted by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Folder {
    /// The folder itself.
    pub entry: Entry,
    /// Its folders.
    pub folders: Vec<Folder>,
    /// Its files.
    pub files: Vec<Entry>,
}

impl Folder {
    /// The folder at `path`: this one or one below it.
    pub(super) fn find(&self, path: &Path) -> Option<&Folder> {
        if self.entry.path == path {
            return Some(self);
        }
        if !path.starts_with(&self.entry.path) {
            return None;
        }
        self.folders.iter().find_map(|folder| folder.find(path))
    }

    /// What the folder holds: its folders, then its files.
    pub(super) fn contents(&self) -> Vec<&Entry> {
        let folders = self.folders.iter().map(|folder| &folder.entry);
        folders.chain(&self.files).collect()
    }

    /// The files of this folder and of every folder below it that pass `filter` and whose
    /// path inside this folder contains `query`, upper and lower case alike.
    pub(super) fn search(&self, query: &str, filter: KindFilter) -> Vec<&Entry> {
        let query = query.to_lowercase();
        let mut found = Vec::new();
        self.collect_matches(&self.entry.path, &query, filter, &mut found);
        found
    }

    fn collect_matches<'a>(
        &'a self,
        root: &Path,
        query: &str,
        filter: KindFilter,
        found: &mut Vec<&'a Entry>,
    ) {
        for file in &self.files {
            let relative = file.path.strip_prefix(root).unwrap_or(&file.path);
            let text = relative.to_string_lossy().to_lowercase();
            if filter.matches(file.kind) && text.contains(query) {
                found.push(file);
            }
        }
        for folder in &self.folders {
            folder.collect_matches(root, query, filter, found);
        }
    }
}

/// Reads the folder `root` and everything below it.
///
/// Names that start with a dot, the registry's `.vmeta` files and the buffers of glTF models
/// ([`companions`]) are left out. A folder that cannot be read is shown empty.
pub(super) fn scan(root: &Path) -> Folder {
    scan_folder(root.to_path_buf(), 0)
}

fn scan_folder(path: PathBuf, depth: usize) -> Folder {
    let (dirs, paths): (Vec<PathBuf>, Vec<PathBuf>) = listed_children(&path)
        .into_iter()
        .partition(|child| child.is_dir());
    let hidden = companions(&paths);
    let mut files: Vec<Entry> = paths
        .into_iter()
        .filter(|file| !hidden.contains(file))
        .map(|file| {
            let kind = AssetKind::of_file(&file);
            Entry::new(file, kind)
        })
        .collect();
    let mut folders: Vec<Folder> = dirs
        .into_iter()
        .filter(|_| depth < MAX_DEPTH)
        .map(|dir| scan_folder(dir, depth + 1))
        .collect();
    folders.sort_by_cached_key(|folder| folder.entry.name.to_lowercase());
    files.sort_by_cached_key(|file| file.name.to_lowercase());
    let mut entry = Entry::new(path, AssetKind::Folder);
    entry.size = (folders.len() + files.len()) as u64;
    Folder {
        entry,
        folders,
        files,
    }
}

/// The paths of what the folder holds that the pane lists. None if it cannot be read.
fn listed_children(path: &Path) -> Vec<PathBuf> {
    match fs::read_dir(path) {
        Ok(read_dir) => read_dir
            .flatten()
            .map(|child| child.path())
            .filter(|child| is_listed(child))
            .collect(),
        Err(e) => {
            log::warn!("Failed to read folder {}: {e}", path.display());
            Vec::new()
        }
    }
}

/// Whether the pane lists the file or folder at `path`.
fn is_listed(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'));
    let vmeta = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(VMETA_EXTENSION));
    !hidden && !vmeta
}

/// The folder a file manager opens to show `path`: the folder itself, or the folder that
/// holds the file.
pub(super) fn file_manager_folder(path: &Path, kind: AssetKind) -> PathBuf {
    if kind == AssetKind::Folder {
        return path.to_path_buf();
    }
    path.parent()
        .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
}
