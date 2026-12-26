//! REQ-EDITOR-301: a copy of an asset in a session without a window.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_assets::{vmeta_path_for, VMeta};

use super::numbered;
use crate::project::ProjectState;
use crate::session::move_asset::{Disk, MoveDisk};
use crate::session::{EditorSession, PlayState};

const HERO: &str = "Content/hero.png";
/// Settings with a field that the engine does not know, and spaces of their own.
const SETTINGS: &str = r#"{ "schema_version": 1,
  "guid":   "550e8400-e29b-41d4-a716-446655440000",
  "type": "texture2d", "note": "mine",
  "import": { "importer": "texture", "srgb": false } }"#;

struct Desk {
    folder: TempDir,
    session: EditorSession,
}

impl Desk {
    /// A project with a picture that has settings.
    fn new() -> Self {
        let folder = TempDir::new().expect("a folder");
        let root = folder.path().join("Shop");
        fs::create_dir_all(&root).expect("a folder");
        ProjectState::create(&root, "Shop").expect("a project");
        fs::create_dir_all(root.join("Content/Art")).expect("a folder");
        fs::write(root.join(HERO), "the hero").expect("a picture");
        fs::write(vmeta_path_for(root.join(HERO)), SETTINGS).expect("the settings");
        let session = open(folder.path());
        Self { folder, session }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.folder.path().join("Shop").join(path)
    }

    fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        fs::write(self.path(path), bytes).expect("a file");
    }

    /// Duplicates the file and waits for the copy.
    fn duplicate(&mut self, path: &str) -> Option<PathBuf> {
        self.session.duplicate_asset(&self.path(path))?;
        self.finish()
    }

    fn finish(&mut self) -> Option<PathBuf> {
        let start = Instant::now();
        while self.session.duplicating() {
            assert!(start.elapsed() < Duration::from_secs(20), "the copy ends");
            std::thread::sleep(Duration::from_millis(2));
            self.session.update_background_work();
        }
        self.session.take_duplicated().pop()
    }

    /// Every file of the project outside of `.vibe`, with its bytes.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut folders = vec![self.path("")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).expect("a folder").flatten() {
                let path = entry.path();
                let bytes = fs::read(&path);
                files.extend(bytes.ok().map(|bytes| (path.clone(), bytes)));
                let is_shown = path.is_dir() && entry.file_name() != ".vibe";
                folders.extend(is_shown.then_some(path));
            }
        }
        files
    }

    /// Whether the folder for copies that are being made is empty or gone.
    fn is_staging_empty(&self) -> bool {
        let staging = fs::read_dir(self.path(".vibe/Importing"));
        staging.map_or(true, |mut left| left.next().is_none())
    }

    fn last_toast(&self) -> &str {
        &self.session.toasts().last().expect("a toast").toast.line
    }
}

fn open(folder: &Path) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(folder.join("preferences.json"));
    let opened = session.open_project(&folder.join("Shop"));
    opened.expect("the project opens");
    session
}

/// Criteria 2 to 4: the bytes, a new identity with the same settings, and nothing else that is
/// new or changed. Both are found by their identities, also by a session that starts later.
#[test]
fn req_editor_301_a_copy_has_an_identity_of_its_own() {
    let mut desk = Desk::new();
    let name = desk.session.name_of_asset(HERO);
    let scene = format!("{{\"picture\": \"{name}\", \"path\": \"{HERO}\"}}");
    desk.write("Content/room.json", &scene);
    let mut expected = desk.files();
    // A game that plays is no reason to refuse.
    desk.session.play_state = PlayState::Playing;

    let copy = desk.duplicate(HERO).expect("a copy");
    assert_eq!(copy, desk.path("Content/hero 2.png"));
    let settings = fs::read_to_string(vmeta_path_for(&copy)).expect("the settings");
    let old = "550e8400-e29b-41d4-a716-446655440000";
    let new = VMeta::load(vmeta_path_for(&copy)).expect("settings").guid;
    assert_ne!(new.to_string(), old);
    assert_eq!(settings, SETTINGS.replace(old, &new.to_string()));
    expected.insert(copy.clone(), b"the hero".to_vec());
    expected.insert(vmeta_path_for(&copy), settings.into_bytes());
    assert_eq!(desk.files(), expected);
    assert!(desk.is_staging_empty());

    let name_of_copy = desk.session.name_of_asset("Content/hero 2.png");
    assert!(name_of_copy.contains(&new.to_string()), "{name_of_copy}");
    for session in [&desk.session, &open(desk.folder.path())] {
        let root = session.asset_root();
        let found = |name: &str| root.path_of(name).expect("the asset").as_str().to_owned();
        assert_eq!(found(&name), HERO);
        assert_eq!(found(&name_of_copy), "Content/hero 2.png");
    }
    assert_eq!(desk.files(), expected, "a later scan gives no new identity");
}

/// Criterion 2: an original without settings stays so while the copy is made.
#[test]
fn req_editor_301_a_copy_of_a_file_without_settings_gets_the_defaults() {
    let mut desk = Desk::new();
    desk.write("Content/late.png", "late");
    let text = super::settings_of_copy(&desk.path("Content/late.png")).expect("settings");
    let kind = VMeta::from_json(&text).expect("settings").asset_type;
    assert!(!vmeta_path_for(desk.path("Content/late.png")).exists());
    let copy = desk.duplicate("Content/late.png").expect("a copy");
    let settings = VMeta::load(vmeta_path_for(copy)).expect("settings");
    assert_eq!(settings.asset_type, kind);
    let original = VMeta::load(vmeta_path_for(desk.path("Content/late.png")));
    assert_ne!(original.expect("from the scan").guid, settings.guid);
}

/// Criterion 5: a model and its copy name the same files, which are not copied.
#[test]
fn req_editor_301_a_model_shares_its_files_with_its_copy() {
    let mut desk = Desk::new();
    desk.write("Content/Art/wheel.bin", "a buffer");
    desk.write("Content/Art/wood.png", "a picture");
    let model = r#"{"buffers":[{"uri":"wheel.bin"}],"images":[{"uri":"wood.png"}]}"#;
    desk.write("Content/Art/cart.gltf", model);
    desk.write("Content/Art/cart.glb", b"glTF, any bytes");
    let before = desk.files().len();
    for (file, name) in [("cart.gltf", "cart 2.gltf"), ("cart.glb", "cart 2.glb")] {
        let copy = desk.duplicate(&format!("Content/Art/{file}"));
        let copy = copy.expect("a copy");
        assert_eq!(copy, desk.path("Content/Art").join(name));
        let same = fs::read(desk.path("Content/Art").join(file)).expect("the model");
        assert_eq!(fs::read(copy).expect("the copy"), same);
    }
    // Two copies, and the settings of both, of both originals and of the picture.
    assert_eq!(desk.files().len(), before + 2 + 5);
}

/// Criterion 6: the first number that is free, also when only a `.vmeta` or a folder has it.
#[test]
fn req_editor_301_a_copy_gets_the_first_free_number() {
    let mut desk = Desk::new();
    let mut copy = |file: &str| {
        let made = desk.duplicate(file).expect("a copy");
        let name = made.file_name().expect("a name").to_owned();
        name.to_string_lossy().into_owned()
    };
    assert_eq!(copy(HERO), "hero 2.png");
    assert_eq!(copy(HERO), "hero 3.png");
    assert_eq!(copy("Content/hero 2.png"), "hero 4.png");
    desk.write("Content/HERO 5.PNG.vmeta", SETTINGS);
    fs::create_dir(desk.path("Content/hero 6.png")).expect("a folder");
    let made = desk.duplicate(HERO).expect("a copy");
    assert_eq!(made, desk.path("Content/hero 7.png"));

    for (stem, parts) in [
        ("rock", ("rock", 1)),
        ("rock 12", ("rock", 12)),
        ("rock 007", ("rock 007", 1)),
        ("rock +7", ("rock +7", 1)),
        ("rock2", ("rock2", 1)),
        (" 2", (" 2", 1)),
        ("a b 3", ("a b", 3)),
    ] {
        assert_eq!(numbered(stem), parts, "{stem}");
    }
}

/// Criterion 7: a scene as it was last saved, and the Console says so. No copy takes a recovery
/// copy that lies about for its own.
#[test]
fn req_editor_301_a_scene_is_copied_as_it_was_saved() {
    let mut desk = Desk::new();
    let room = desk.path("Content/room.vscene");
    desk.session.new_scene();
    desk.session.create_entity("Cube");
    desk.session.save_active_scene_as(&room, Instant::now());
    let start = Instant::now();
    while desk.session.background_work_runs() {
        assert!(start.elapsed() < Duration::from_secs(20), "the save ends");
        std::thread::sleep(Duration::from_millis(2));
        desk.session.update_background_work();
    }
    let saved = fs::read(&room).expect("the scene");
    desk.session.create_entity("Lamp");
    desk.session.take_notices();
    let recovery = crate::session::autosave_path(&desk.path("Content/room 2.vscene"));
    fs::write(&recovery, "of a scene that is gone").expect("a file");

    let copy = desk.duplicate("Content/room.vscene").expect("a copy");
    assert_eq!(copy, desk.path("Content/room 3.vscene"));
    assert_eq!(fs::read(&copy).expect("the copy"), saved);
    let notices = desk.session.take_notices();
    let told = notices.iter().any(|n| n.message.contains("last saved"));
    assert!(told, "{notices:?}");
    let document = desk.session.active_document().expect("the scene");
    assert_eq!(document.entities.len(), 2, "the open scene stays");
}

/// Criterion 8: what cannot be copied is refused with the reason, and nothing changes.
#[test]
fn req_editor_301_a_copy_that_is_refused_changes_nothing() {
    let mut desk = Desk::new();
    desk.write("Content/notes.txt", "notes");
    desk.write("Content/broken.png", "a picture");
    desk.write("Content/broken.png.vmeta", "{ no settings");
    fs::create_dir(desk.path("Content/.hidden")).expect("a folder");
    desk.write("Content/.hidden/old.png", "old");
    desk.write("outside.png", "outside");
    let before = desk.files();
    for (file, why) in [
        ("Content/gone.png", "gone"),
        ("Content/Art", "folder"),
        ("Content/notes.txt", "not an asset"),
        ("Content/broken.png", "not the JSON"),
        ("Content/.hidden/old.png", "is hidden"),
        ("outside.png", "outside of the content"),
    ] {
        assert_eq!(desk.duplicate(file), None, "{file}");
        let reason = desk.last_toast();
        assert!(reason.contains(why), "{file}: {reason}");
    }
    assert_eq!(desk.files(), before);
}

/// A disk on which the rename with this number fails.
struct FailingAt(AtomicUsize);

impl MoveDisk for FailingAt {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.0.fetch_sub(1, Ordering::Relaxed) == 1 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        Disk.rename(from, to)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        Disk.write(path, bytes)
    }
}

/// A content folder on another disk than the project, where no file can be renamed to.
struct Elsewhere;

impl MoveDisk for Elsewhere {
    fn rename(&self, _: &Path, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::CrossesDevices.into())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        Disk.write(path, bytes)
    }
}

/// Criterion 8: a failure at the settings or at the file leaves nothing, and a content folder
/// on another disk is no failure.
#[test]
fn req_editor_301_a_copy_that_fails_leaves_nothing() {
    let mut desk = Desk::new();
    let before = desk.files();
    for failing in [1, 2] {
        let disk = FailingAt(AtomicUsize::new(failing));
        desk.session.set_move_disk(Arc::new(disk));
        assert_eq!(desk.duplicate(HERO), None);
        assert_eq!(desk.files(), before, "rename {failing}");
        assert!(desk.is_staging_empty());
        assert!(desk.last_toast().contains("disk is full"));
    }
    desk.session.set_move_disk(Arc::new(Elsewhere));
    let copy = desk.duplicate(HERO).expect("a copy");
    assert_eq!(fs::read(&copy).expect("the copy"), b"the hero");
    assert_eq!(desk.files().len(), before.len() + 2);
}

/// Criterion 8: a cancel, and another project, leave nothing.
#[test]
fn req_editor_301_a_cancelled_copy_leaves_nothing() {
    let mut desk = Desk::new();
    let before = desk.files();
    let task = desk.session.duplicate_asset(&desk.path(HERO));
    assert!(desk.session.cancel(task.expect("a task")));
    assert_eq!(desk.finish(), None);
    assert_eq!(desk.files(), before);

    desk.session.duplicate_asset(&desk.path(HERO));
    let root = desk.path("");
    desk.session.open_project(&root).expect("the project opens");
    assert!(!desk.session.duplicating());
    assert_eq!(desk.files(), before);
    assert!(desk.is_staging_empty());
}
