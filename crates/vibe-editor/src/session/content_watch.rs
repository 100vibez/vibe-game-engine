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

use vibe_assets::{each_asset_file, vmeta::VMETA_EXTENSION};

use super::background_build::{changed_files, Snapshot, LOOK_INTERVAL};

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
        let now = look_into(&self.folders);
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

/// The files of the assets under `folders`, as they are now. What cannot be read is left out.
fn look_into(folders: &[PathBuf]) -> Snapshot {
    let mut snapshot = Snapshot::new();
    each_asset_file(folders, &mut |file| {
        let Ok(file) = file else {
            return;
        };
        if let Ok(meta) = fs::metadata(file) {
            snapshot.insert(file.to_owned(), (meta.len(), meta.modified().ok()));
        }
    });
    snapshot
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

    /// A linked folder is looked at as the engine does it: once, under the name of the link.
    #[cfg(unix)]
    #[test]
    fn req_editor_269_the_files_of_a_linked_folder_are_seen() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::TempDir::new().expect("a folder");
        let root = canonical(dir.path());
        let (content, shared) = (root.join("Content"), root.join("shared"));
        for folder in [&content, &shared] {
            fs::create_dir(folder).expect("a folder");
        }
        fs::write(shared.join("wall.png"), "a").expect("a file");
        symlink(&shared, content.join("Common")).expect("a link");
        symlink(&root, content.join("up")).expect("a link that leads out");
        let seen = look_into(std::slice::from_ref(&content));
        let names: Vec<_> = seen.keys().map(|path| name_of(&root, path)).collect();
        assert_eq!(names, [Some("Content/Common/wall.png".to_owned())]);

        fs::write(shared.join("wall.png"), "longer").expect("a file");
        let now = look_into(std::slice::from_ref(&content));
        let changed: Vec<_> = changed_files(&seen, &now).into_iter().collect();
        assert_eq!(changed, [content.join("Common/wall.png").as_path()]);
    }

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
