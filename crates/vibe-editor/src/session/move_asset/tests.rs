//! REQ-EDITOR-276: renaming and moving an asset in a session without a window.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;
use vibe_assets::vmeta_path_for;
use vibe_renderer::Sprite;
use vibe_scene::{ComponentData, EntityData, SceneDocument};

use super::{Disk, MoveDisk, MoveError, MovePlan, UserPlace};
use crate::project::ProjectState;
use crate::session::{EditorSession, PlayState};

mod models;
mod scenes;

const HERO: &str = "Content/hero.png";

/// A session with a project that has a picture and a folder for it.
struct Desk {
    folder: TempDir,
    session: EditorSession,
}

impl Desk {
    fn new() -> Self {
        let folder = TempDir::new().expect("a folder");
        let root = folder.path().join("Shop");
        fs::create_dir_all(&root).expect("a folder");
        ProjectState::create(&root, "Shop").expect("a project");
        fs::create_dir_all(root.join("Content/Art")).expect("a folder");
        fs::write(root.join(HERO), "the hero").expect("a picture");
        let session = Self::open(folder.path());
        Self { folder, session }
    }

    fn open(folder: &Path) -> EditorSession {
        let preferences = folder.join("preferences.json");
        let mut session = EditorSession::with_preferences_path(preferences);
        let opened = session.open_project(&folder.join("Shop"));
        opened.expect("the project opens");
        session
    }

    fn path(&self, path: &str) -> PathBuf {
        self.folder.path().join("Shop").join(path)
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.path(path), text).expect("a file");
    }

    fn plan(&self, from: &str, folder: &str, name: &str) -> Result<Option<MovePlan>, String> {
        let session = &self.session;
        session.plan_move(&self.path(from), &self.path(folder), name)
    }

    fn move_to(&mut self, from: &str, folder: &str, name: &str) -> Result<(), MoveError> {
        let plan = self.plan(from, folder, name).expect("it can move");
        self.session.move_asset(&plan.expect("another place"))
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
}

/// A scene with one sprite that shows `picture`.
fn scene_of(entity: &str, picture: &str) -> SceneDocument {
    let mut scene = SceneDocument::new("Room");
    let mut entity = EntityData::new(entity);
    let sprite = Sprite {
        picture: Some(picture.to_owned()),
        ..Sprite::default()
    };
    let value = serde_json::to_value(sprite).expect("a sprite");
    let component = ComponentData(value);
    entity.components.insert("Sprite".to_owned(), component);
    scene.entities.push(entity);
    scene
}

/// Criterion 1: the file keeps its bytes, its identity and its settings, a scene that names it
/// by identity finds it and is not written, and a session that starts later finds it too.
#[test]
fn req_editor_276_an_asset_keeps_its_identity_and_no_scene_is_written() {
    let mut desk = Desk::new();
    let name = desk.session.name_of_asset(HERO);
    assert!(name.starts_with("asset://guid/"), "{name}");
    let scene = scene_of("Hero", &name).to_json().expect("the text");
    desk.write("Content/Room.vscene", &scene);
    let beside = fs::read(vmeta_path_for(desk.path(HERO))).expect("the .vmeta");
    desk.session.select_asset(desk.path(HERO));

    let plan = desk.plan(HERO, "Content/Art", "king.png");
    assert_eq!(plan.expect("free").expect("a move").by_path(), []);
    desk.move_to(HERO, "Content/Art", "king.png")
        .expect("moved");

    let new = "Content/Art/king.png";
    assert!(!desk.path(HERO).exists() && !vmeta_path_for(desk.path(HERO)).exists());
    assert_eq!(fs::read(desk.path(new)).expect("the file"), b"the hero");
    let moved = fs::read(vmeta_path_for(desk.path(new))).expect("the .vmeta");
    assert_eq!(moved, beside);
    let after = fs::read_to_string(desk.path("Content/Room.vscene"));
    assert_eq!(after.expect("the scene"), scene);
    assert_eq!(desk.session.selected_asset_path, Some(desk.path(new)));

    // Another file at the old path is another asset.
    desk.write(HERO, "somebody else");
    for session in [&desk.session, &Desk::open(desk.folder.path())] {
        let found = session.asset_root().path_of(&name).expect("the asset");
        assert_eq!(found.as_str(), new);
        let registry = session.asset_registry.as_ref().expect("a registry");
        let entry = registry.get_by_path("Art/king.png").expect("an entry");
        assert!(name.contains(&entry.guid.to_string()), "{name}");
    }
}

/// Criterion 6 and "Names": what cannot move says why, and nothing is written.
#[test]
fn req_editor_276_a_move_that_is_refused_changes_nothing() {
    let desk = Desk::new();
    fs::create_dir_all(desk.path("Content/.hidden")).expect("a folder");
    fs::create_dir_all(desk.path("Elsewhere")).expect("a folder");
    desk.write("Content/Art/King.png", "taken");
    desk.write("Content/Art/late.png.vmeta", "left over");
    desk.write("Content/notes.txt", "no asset");
    desk.write("Content/broken.png", "a picture");
    desk.write("Content/broken.png.vmeta", "{");
    let before = desk.files();
    let cases = [
        (HERO, "Content", "hero.jpg", "end in .png"),
        (HERO, "Content", "../hero.png", "the character /"),
        (HERO, "Content", "Hero.png", "capital and small letters"),
        (HERO, "Content/Art", "king.png", "exists already"),
        (
            HERO,
            "Content/Art",
            "late.png",
            "late.png.vmeta exists already",
        ),
        (HERO, "Content/Nowhere", "hero.png", "There is no folder"),
        (HERO, "Content/.hidden", "hero.png", "is hidden"),
        (HERO, "Elsewhere", "hero.png", "outside of the content"),
        ("Content/gone.png", "Content", "b.png", "is gone"),
        ("Content/Art", "Content", "Pictures", "A folder cannot move"),
        ("Content/notes.txt", "Content", "b.txt", "not an asset"),
        ("Content/broken.png", "Content", "b.png", "is not the JSON"),
    ];
    for (from, folder, name, why) in cases {
        let refused = desk.plan(from, folder, name).expect_err(name);
        assert!(
            refused.contains(why),
            "{from} to {folder}/{name}: {refused}"
        );
    }
    assert_eq!(
        desk.plan(HERO, "Content", "hero.png"),
        Ok(None),
        "it is there"
    );
    assert_eq!(desk.files(), before);
}

/// Criterion 8.
#[test]
fn req_editor_276_nothing_moves_while_a_game_plays() {
    let mut desk = Desk::new();
    let plan = desk.plan(HERO, "Content", "king.png").expect("free");
    let before = desk.files();
    desk.session.play_state = PlayState::Playing;
    let refused = desk.session.move_asset(&plan.expect("a move"));
    let reason = "Stop the game first".to_owned();
    assert_eq!(refused, Err(MoveError::Refused(reason)));
    assert_eq!(desk.files(), before);
}

impl Desk {
    /// Files that name the hero by its path, by its identity and by other paths.
    fn with_users(&mut self) {
        let identity = self.session.name_of_asset(HERO);
        let text = |scene: &SceneDocument| scene.to_json().expect("the text");
        let mut old = scene_of("Old", HERO);
        let own = ComponentData(serde_json::json!({ "face": HERO }));
        old.entities[0]
            .components
            .insert("OfTheGame".to_owned(), own);
        self.write("Content/Old.vscene", &text(&old));
        self.write("Content/New.vscene", &text(&scene_of("New", &identity)));
        self.write(
            "Content/Other.vscene",
            &text(&scene_of("Other", "Content/hero.png2")),
        );
        self.write("Content/Broken.vscene", "{");
        self.write(
            "Content/Art/a.vsheet",
            "# hero.png\npicture = \"Content/hero.png\"\n",
        );
        fs::create_dir_all(self.path("Source/src")).expect("a folder");
        self.write(
            "Source/src/main.rs",
            "\nload(\"hero.png\");\nload(\"my/hero.png\");\n",
        );
        self.session.new_scene();
        let open = self.session.active_document_mut().expect("a scene");
        *open = scene_of("Unsaved", HERO);
    }
}

/// Where a plan finds the names, by the name of the file.
fn found_by(plan: &MovePlan) -> Vec<(String, UserPlace)> {
    let users = plan.by_path().iter().map(|user| {
        let file = user.file.file_name().expect("a name").to_string_lossy();
        (file.into_owned(), user.place.clone())
    });
    users.collect()
}

/// Criterion 3: the list has every place that names the asset by its path, and no other.
#[test]
fn req_editor_276_the_list_says_what_names_the_asset_by_its_path() {
    let mut desk = Desk::new();
    desk.with_users();
    let plan = desk.plan(HERO, "Content/Art", "hero.png").expect("free");
    let plan = plan.expect("a move");
    let found = found_by(&plan);
    let has = |file: &str, place: UserPlace| {
        let there = found.iter().any(|(name, at)| name == file && *at == place);
        assert!(there, "{file}: {place:?} in {found:?}");
    };
    has("Old.vscene", UserPlace::Entity("Old".to_owned()));
    has("Old.vscene", UserPlace::OtherField);
    has("a.vsheet", UserPlace::Line(2));
    has("main.rs", UserPlace::Line(2));
    has("Untitled Scene", UserPlace::Entity("Unsaved".to_owned()));
    let is_broken = |(file, place): &(String, UserPlace)| {
        file == "Broken.vscene" && matches!(place, UserPlace::Unreadable(_))
    };
    assert!(found.iter().any(is_broken), "{found:?}");
    assert_eq!(found.len(), 6, "{found:?}");

    // Another user since the person saw the list.
    let late = scene_of("Late", HERO).to_json().expect("the text");
    desk.write("Content/Late.vscene", &late);
    let before = desk.files();
    let refused = desk.session.move_asset(&plan);
    assert!(matches!(refused, Err(MoveError::Refused(_))), "{refused:?}");
    assert_eq!(desk.files(), before);
}

/// A disk on which the renames with these numbers fail, counted from 1.
struct FailingDisk {
    fail: Vec<usize>,
    count: std::sync::Mutex<usize>,
}

impl MoveDisk for FailingDisk {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut count = self.count.lock().expect("the count");
        *count += 1;
        if self.fail.contains(&count) {
            return Err(io::Error::from(io::ErrorKind::StorageFull));
        }
        Disk.rename(from, to)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        Disk.write(path, bytes)
    }
}

/// Criterion 9: the files go back, and one that cannot is named with its place.
#[test]
fn req_editor_276_a_move_that_fails_puts_the_files_back() {
    let mut desk = Desk::new();
    let before = desk.files();
    let mut fail = |fail: &[usize]| {
        let disk = FailingDisk {
            fail: fail.to_vec(),
            count: std::sync::Mutex::default(),
        };
        desk.session.set_move_disk(Arc::new(disk));
        let failed = desk.move_to(HERO, "Content/Art", "king.png");
        let Err(MoveError::Failed(failure)) = failed else {
            panic!("{failed:?}");
        };
        assert_eq!(failure.reason, "The disk is full");
        assert_eq!(failure.file, vmeta_path_for(desk.path(HERO)));
        (failure.left, desk.files())
    };
    assert_eq!(fail(&[2]), (Vec::new(), before));

    let (left, _) = fail(&[2, 3]);
    assert_eq!(left.len(), 1);
    let new = desk.path("Content/Art/king.png");
    assert_eq!((&left[0].was, &left[0].is), (&desk.path(HERO), &new));
    assert!(new.is_file() && !desk.path(HERO).exists());
    let notices = desk.session.take_notices();
    let told = format!("{HERO} is at Content/Art/king.png now");
    assert!(
        notices
            .iter()
            .any(|notice| notice.message.starts_with(&told)),
        "{notices:?}"
    );
}
