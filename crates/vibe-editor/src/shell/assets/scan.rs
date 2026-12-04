//! What the Assets pane shows, read from the file system: no drawing here.

use std::fs;
use std::path::{Path, PathBuf};

use crate::scene::is_scene_file;

/// How deep the scan goes below the content folder. It stops a loop of links.
const MAX_DEPTH: usize = 32;
/// The extension of the files in which the asset registry keeps an asset's id.
const VMETA_EXTENSION: &str = "vmeta";

/// What kind of file an entry is, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AssetKind {
    /// A directory.
    Folder,
    /// A 3D model: `.gltf` or `.glb`.
    Model,
    /// An image: `.png`, `.jpg` or `.jpeg`.
    Image,
    /// A scene: a file whose name ends in `.scene.json`.
    Scene,
    /// Any other file.
    Other,
}

impl AssetKind {
    /// The kind of a file, from the ending of its name; case is ignored.
    pub(super) fn of_file(path: &Path) -> Self {
        if is_scene_file(path) {
            return Self::Scene;
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_lowercase);
        match extension.as_deref() {
            Some("gltf" | "glb") => Self::Model,
            Some("png" | "jpg" | "jpeg") => Self::Image,
            _ => Self::Other,
        }
    }

    /// The word shown on a tile that has no picture.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Model => "Model",
            Self::Image => "Image",
            Self::Scene => "Scene",
            Self::Other => "File",
        }
    }
}

/// The type filter of the pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum TypeFilter {
    /// Every file.
    #[default]
    All,
    /// Models only.
    Meshes,
    /// Images only.
    Textures,
    /// Scenes only.
    Scenes,
    /// Files of no known kind only.
    Other,
}

impl TypeFilter {
    /// Every filter, in the order of the buttons.
    pub(super) const ALL: [Self; 5] = [
        Self::All,
        Self::Meshes,
        Self::Textures,
        Self::Scenes,
        Self::Other,
    ];

    /// The text of the filter's button.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Meshes => "Meshes",
            Self::Textures => "Textures",
            Self::Scenes => "Scenes",
            Self::Other => "Other",
        }
    }

    /// Whether a file of `kind` passes the filter.
    pub(super) fn matches(self, kind: AssetKind) -> bool {
        match self {
            Self::All => true,
            Self::Meshes => kind == AssetKind::Model,
            Self::Textures => kind == AssetKind::Image,
            Self::Scenes => kind == AssetKind::Scene,
            Self::Other => kind == AssetKind::Other,
        }
    }
}

/// A file or a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    /// The full path.
    pub path: PathBuf,
    /// The file name, with its extension.
    pub name: String,
    /// What it is.
    pub kind: AssetKind,
}

impl Entry {
    fn new(path: PathBuf, kind: AssetKind) -> Self {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        Self { path, name, kind }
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
    pub(super) fn search(&self, query: &str, filter: TypeFilter) -> Vec<&Entry> {
        let query = query.to_lowercase();
        let mut found = Vec::new();
        self.collect_matches(&self.entry.path, &query, filter, &mut found);
        found
    }

    fn collect_matches<'a>(
        &'a self,
        root: &Path,
        query: &str,
        filter: TypeFilter,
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
/// Names that start with a dot and the registry's `.vmeta` files are left out. A folder that
/// cannot be read is shown empty.
pub(super) fn scan(root: &Path) -> Folder {
    scan_folder(root.to_path_buf(), 0)
}

fn scan_folder(path: PathBuf, depth: usize) -> Folder {
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for child in listed_children(&path) {
        if !child.is_dir() {
            let kind = AssetKind::of_file(&child);
            files.push(Entry::new(child, kind));
        } else if depth < MAX_DEPTH {
            folders.push(scan_folder(child, depth + 1));
        }
    }
    folders.sort_by_cached_key(|folder| folder.entry.name.to_lowercase());
    files.sort_by_cached_key(|file| file.name.to_lowercase());
    Folder {
        entry: Entry::new(path, AssetKind::Folder),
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
