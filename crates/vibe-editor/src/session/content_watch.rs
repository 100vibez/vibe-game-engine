//! While a game plays in the Viewport, a thread looks at the files of the project's content
//! twice a second, as the build in the background looks at the sources (ADR-0114), and says
//! which changed; the session tells the game (REQ-EDITOR-269, step 5 of ADR-0115). It also says
//! when a `.vmeta` file is new, changed or gone, which have the identities of the assets.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use vibe_assets::vmeta::VMETA_EXTENSION;

use super::background_build::{changed_files, Snapshot, LOOK_INTERVAL};

/// How deep below a folder of the content the thread looks.
const MAX_DEPTH: usize = 16;

/// What the thread says.
enum Seen {
    /// The file with this name changed.
    File(String),
    /// A `.vmeta` file is new, changed or gone.
    Identities,
}

/// What changed since the last call of [`ContentWatch::take`].
#[derive(Default)]
pub(super) struct Changes {
    /// Whether a `.vmeta` file is new, changed or gone.
    pub(super) identities: bool,
    /// The names of the files that changed, each once, in the order in which they settled.
    pub(super) files: Vec<String>,
}

/// The thread, and what it said.
pub(super) struct ContentWatch {
    changed: Receiver<Seen>,
    stop: Arc<AtomicBool>,
}

impl ContentWatch {
    /// Starts looking at the files below `folders`, which are named by their paths in the
    /// folder `root` of the project.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub(super) fn start(root: PathBuf, folders: Vec<PathBuf>) -> std::io::Result<Self> {
        let (send, changed) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let looker = Looker {
            root: canonical(&root),
            folders: folders.iter().map(|folder| canonical(folder)).collect(),
            send,
            stop: Arc::clone(&stop),
            last: None,
            settling: BTreeMap::new(),
            metadata: None,
        };
        std::thread::Builder::new()
            .name("watch the content".to_owned())
            .spawn(move || looker.run())?;
        Ok(Self { changed, stop })
    }

    /// What changed since the last call. Never waits.
    pub(super) fn take(&self) -> Changes {
        let mut changes = Changes::default();
        for seen in self.changed.try_iter() {
            match seen {
                Seen::File(name) if changes.files.contains(&name) => {}
                Seen::File(name) => changes.files.push(name),
                Seen::Identities => changes.identities = true,
            }
        }
        changes
    }
}

impl Drop for ContentWatch {
    /// The thread ends after its next look; nothing waits for it.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The state of the thread.
struct Looker {
    root: PathBuf,
    folders: Vec<PathBuf>,
    send: Sender<Seen>,
    stop: Arc<AtomicBool>,
    /// The last look, from which a change is seen.
    last: Option<Snapshot>,
    /// The files that changed and are not said yet, each as it was when it changed: a file
    /// is said once a look finds it as the look before did, so that a file that is being
    /// written is not read half written.
    settling: BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>)>,
    /// The `.vmeta` files as they were when the thread said it last, or at its first look.
    metadata: Option<Snapshot>,
}

impl Looker {
    fn run(mut self) {
        while !self.stop.load(Ordering::Relaxed) {
            if !self.look() {
                return;
            }
            std::thread::sleep(LOOK_INTERVAL);
        }
    }

    /// One look. Returns `false` when nobody listens any more.
    fn look(&mut self) -> bool {
        let mut now = Snapshot::new();
        for folder in &self.folders {
            look_into(folder, 0, &mut now);
        }
        if self.has_new_identities(&now) && self.send.send(Seen::Identities).is_err() {
            return false;
        }
        let settled = self.settle(&now);
        if let Some(last) = self.last.take() {
            let changed = changed_files(&last, &now);
            let changed = changed
                .into_iter()
                .filter(|path| !settled.iter().any(|p| p == path));
            let present = changed.filter_map(|path| Some((path.to_path_buf(), *now.get(path)?)));
            self.settling.extend(present);
        }
        self.last = Some(now);
        let names = settled.iter().filter_map(|path| name_of(&self.root, path));
        names
            .into_iter()
            .all(|name| self.send.send(Seen::File(name)).is_ok())
    }

    /// Whether the `.vmeta` files are others than at the last time this said so, and are the
    /// same at two looks in a row. One that is gone counts too.
    fn has_new_identities(&mut self, now: &Snapshot) -> bool {
        let Some(last) = &self.last else {
            self.metadata = Some(metadata_of(now));
            return false;
        };
        let metadata = metadata_of(now);
        let is_new = metadata == metadata_of(last) && self.metadata.as_ref() != Some(&metadata);
        if is_new {
            self.metadata = Some(metadata);
        }
        is_new
    }

    /// The files that changed before and are as they were at the last look, which are said
    /// now. Those that changed again wait for another look; those that are gone are dropped.
    fn settle(&mut self, now: &Snapshot) -> Vec<PathBuf> {
        let mut settled = Vec::new();
        for (path, seen) in std::mem::take(&mut self.settling) {
            match now.get(&path) {
                Some(look) if *look == seen => settled.push(path),
                Some(look) => {
                    self.settling.insert(path, *look);
                }
                None => {}
            }
        }
        settled
    }
}

/// The `.vmeta` files of a look.
fn metadata_of(snapshot: &Snapshot) -> Snapshot {
    let is_metadata = |path: &Path| path.extension().is_some_and(|end| end == VMETA_EXTENSION);
    let files = snapshot.iter().filter(|(path, _)| is_metadata(path));
    files.map(|(path, seen)| (path.clone(), *seen)).collect()
}

/// Adds the files below `folder` to `snapshot`, without hidden files and folders.
fn look_into(folder: &Path, depth: usize, snapshot: &mut Snapshot) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            if depth < MAX_DEPTH {
                look_into(&path, depth + 1, snapshot);
            }
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            snapshot.insert(path, (meta.len(), meta.modified().ok()));
        }
    }
}

/// The name of a file as the game names its assets: its path in the folder of the project,
/// with `/` between the folders. The import settings beside a file (`.vmeta`) name the file
/// that they are the settings of, which is read again with them.
fn name_of(root: &Path, path: &Path) -> Option<String> {
    let inside = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = inside
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    let name = parts.join("/");
    let suffix = format!(".{VMETA_EXTENSION}");
    Some(
        name.strip_suffix(&suffix)
            .map_or(name.clone(), str::to_owned),
    )
}

/// The path with its links resolved, or the path as it is when that fails.
fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_269_a_file_is_named_by_its_path_in_the_project() {
        let root = Path::new("/p");
        let name = name_of(root, Path::new("/p/Content/Textures/wall.png"));
        assert_eq!(name.as_deref(), Some("Content/Textures/wall.png"));
        let settings = name_of(root, Path::new("/p/Content/wall.png.vmeta"));
        assert_eq!(
            settings.as_deref(),
            Some("Content/wall.png"),
            "the settings of a file"
        );
        assert_eq!(name_of(root, Path::new("/elsewhere/a.png")), None);
    }
}
