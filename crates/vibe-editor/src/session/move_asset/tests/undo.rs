//! REQ-EDITOR-304: undo and redo of what was done to files, in a session without a window. A
//! folder is the trash.

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vibe_assets::vmeta_path_for;

use super::delete::Folder;
use super::{scene_of, Desk, FailingDisk, HERO};
use crate::session::PlayState;

const COPY: &str = "Content/hero 2.png";

impl Desk {
    fn undo(&mut self) -> bool {
        self.session.undo_file_step()
    }

    fn redo(&mut self) -> bool {
        self.session.redo_file_step()
    }

    /// Undoes and does again, twice, and checks every file of the project each time.
    fn goes_back_and_forth(&mut self, before: &super::Files) {
        let after = self.files();
        assert_ne!(*before, after);
        for _ in 0..2 {
            assert!(self.undo(), "{}", self.told());
            assert_same(&self.files(), before);
            assert!(self.redo(), "{}", self.told());
            assert_same(&self.files(), &after);
        }
    }

    /// Every file of the project, when each asset has its `.vmeta`.
    fn settled(&mut self) -> super::Files {
        self.session.read_moved_content();
        self.files()
    }

    /// The last line of the Console.
    fn told(&mut self) -> String {
        let last = self.session.take_notices().pop();
        last.map(|notice| notice.message).unwrap_or_default()
    }

    /// Undo is refused with a reason that has `why`, and changes no file.
    fn refuses_undo(&mut self, why: &str) {
        let before = self.files();
        assert!(!self.undo());
        let told = self.told();
        assert!(told.contains(why), "{told}");
        assert_eq!(self.files(), before);
    }

    fn duplicate(&mut self, file: &str) {
        let started = self.session.duplicate_asset(&self.path(file));
        assert!(started.is_some());
        let start = Instant::now();
        while self.session.duplicating() {
            assert!(start.elapsed() < Duration::from_secs(20), "the copy ends");
            std::thread::sleep(Duration::from_millis(2));
            self.session.update_background_work();
        }
    }

    fn delete(&mut self, file: &str) {
        let plan = self.plan_delete(file).expect("it can go");
        assert!(self.session.delete_asset(&plan).is_some());
    }
}

/// Checks that the files are the same, and names those that are not.
fn assert_same(is: &super::Files, was: &super::Files) {
    let text = |files: &super::Files, file| {
        let bytes = files.get(file).cloned().unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    };
    for file in is.keys().chain(was.keys()) {
        assert_eq!(text(is, file), text(was, file), "{}", file.display());
        assert_eq!(is.contains_key(file), was.contains_key(file));
    }
}

/// Criteria 1 and 2: a rename and a move, with the identity.
#[test]
fn req_editor_304_a_move_goes_back_and_forth() {
    let mut desk = Desk::new();
    let name = desk.session.name_of_asset(HERO);
    let before = desk.files();
    desk.move_to(HERO, "Content", "king.png").expect("renamed");
    let label = desk.session.file_step_to_undo();
    assert_eq!(label.as_deref(), Some("Rename hero.png"));
    let renamed = desk.files();
    desk.goes_back_and_forth(&before);

    desk.move_to("Content/king.png", "Content/Art", "king.png")
        .expect("moved");
    desk.goes_back_and_forth(&renamed);
    assert!(desk.undo() && desk.undo());
    assert_eq!(desk.files(), before);
    assert!(!desk.undo(), "nothing is left");
    let found = desk.session.asset_root().path_of(&name);
    assert_eq!(found.expect("the asset").as_str(), HERO);
    let label = desk.session.file_step_to_redo();
    assert_eq!(label.as_deref(), Some("Rename hero.png"));

    // Something new takes the place of what was undone.
    desk.move_to(HERO, "Content", "queen.png").expect("renamed");
    assert_eq!(desk.session.file_step_to_redo(), None);
}

/// Criterion 2: a model goes back with exactly the files that came with it, and its links have
/// the text of before.
#[test]
fn req_editor_304_a_model_goes_back_with_what_came_along() {
    let mut desk = Desk::new();
    desk.with_models();
    desk.write("Content/Art/other.bin", "other");
    let text = r#"{"buffers":[{"uri":"other.bin"}]}"#;
    desk.write("Content/Art/other.gltf", text);
    let before = desk.settled();
    desk.move_to("Content/Models/cart.gltf", "Content/Art", "cart.gltf")
        .expect("moved");
    desk.goes_back_and_forth(&before);
    assert!(desk.undo());
    assert!(
        !desk.path("Content/Art/own files").exists(),
        "a folder that the move made goes"
    );

    let rust = "Content/Shared/rust.png";
    desk.move_to(rust, "Content/Art", "iron.png")
        .expect("moved");
    desk.goes_back_and_forth(&before);
}

/// Criterion 2: an open scene follows, and the project starts with it.
#[test]
fn req_editor_304_an_open_scene_follows() {
    let mut desk = Desk::new();
    let tab = desk.with_room();
    desk.start_with("Scenes/Room.vscene");
    let before = desk.settled();
    let room = "Content/Scenes/Room.vscene";
    desk.session.create_entity("Chair");
    desk.move_to(room, "Content/Art", "Hall.vscene")
        .expect("moved");
    desk.goes_back_and_forth(&before);
    assert!(desk.undo());
    let scene = desk.session.scenes.active_scene().expect("open");
    assert_eq!(scene.tab_id(), tab);
    assert_eq!(scene.path(), Some(desk.path(room).as_path()));
    assert!(scene.is_dirty(), "its changes stay");
    let project = desk.session.project.as_ref().expect("a project");
    let start = project.descriptor.startup.default_scene.as_deref();
    assert_eq!(start, Some("Scenes/Room.vscene"));
}

/// Criteria 1 and 3: a new folder goes when it is empty.
#[test]
fn req_editor_304_a_new_folder_goes_when_it_is_empty() {
    let mut desk = Desk::new();
    let content = desk.path("Content");
    let folder = desk.session.make_folder(&content, "Props").expect("made");
    assert!(desk.undo());
    assert!(!folder.exists());
    assert!(desk.redo());
    assert!(folder.is_dir());

    desk.write("Content/Props/new.png", "new");
    desk.refuses_undo("The folder is not empty");
    fs::remove_file(folder.join("new.png")).expect("removed");
    assert!(desk.undo(), "the step is still there");

    assert!(desk.redo());
    fs::remove_dir(&folder).expect("removed");
    desk.refuses_undo("The folder is gone");
    assert_eq!(desk.session.file_step_to_undo(), None);
}

/// Criteria 1 and 2: a copy comes back with the identity that it had.
#[test]
fn req_editor_304_a_copy_keeps_its_identity() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.session.name_of_asset(HERO);
    let before = desk.files();
    desk.duplicate(HERO);
    assert!(desk.path(COPY).is_file());
    let name = desk.session.name_of_asset(COPY);
    desk.goes_back_and_forth(&before);
    let found = desk.session.asset_root().path_of(&name);
    assert_eq!(found.expect("the asset").as_str(), COPY);

    let scene = scene_of("Hero", &name).to_json().expect("the text");
    desk.write("Content/Room.vscene", &scene);
    desk.refuses_undo("Room.vscene uses it now");
}

/// Criteria 1 and 2: a deleted model comes back with its files, and what uses it finds it.
#[test]
fn req_editor_304_a_deleted_asset_comes_back() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.with_models();
    let cart = "Content/Models/cart.gltf";
    let name = desk.session.name_of_asset(cart);
    let before = desk.settled();
    desk.delete(cart);
    let label = desk.session.file_step_to_undo();
    assert_eq!(label.as_deref(), Some("Delete cart.gltf"));
    desk.goes_back_and_forth(&before);
    assert!(desk.undo());
    let found = desk.session.asset_root().path_of(&name);
    assert_eq!(found.expect("the asset").as_str(), cart);
    assert!(desk.trash().is_empty());
}

/// Criterion 3: no file is written over, and another file at a place is left alone.
#[test]
fn req_editor_304_a_place_that_is_taken_refuses() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.session.name_of_asset(HERO);
    desk.delete(HERO);
    desk.write("Content/Hero.png", "somebody else");
    desk.refuses_undo("Hero.png is in its place");
    fs::remove_file(desk.path("Content/Hero.png")).expect("removed");
    assert!(desk.undo());

    desk.move_to(HERO, "Content", "king.png").expect("renamed");
    desk.write(HERO, "somebody else");
    desk.refuses_undo("hero.png exists already");
    fs::remove_file(desk.path(HERO)).expect("removed");
    assert!(desk.undo());
}

/// Criterion 3: what is at the place is not what the step left.
#[test]
fn req_editor_304_another_asset_at_the_place_refuses() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.session.name_of_asset(HERO);
    desk.move_to(HERO, "Content", "king.png").expect("renamed");
    let king = desk.path("Content/king.png");
    let settings = fs::read(vmeta_path_for(&king)).expect("the .vmeta");
    fs::remove_file(vmeta_path_for(&king)).expect("removed");
    desk.refuses_undo("king.png is another asset now");
    fs::write(vmeta_path_for(&king), settings).expect("written");

    desk.write("Content/a.vsheet", "picture = \"Content/king.png\"\n");
    desk.refuses_undo("a.vsheet names it by its path now");
    fs::remove_file(desk.path("Content/a.vsheet")).expect("removed");
    desk.session.play_state = PlayState::Playing;
    desk.refuses_undo("Stop the game first");
    desk.session.play_state = PlayState::Editing;
    assert!(desk.undo());

    desk.move_to(HERO, "Content", "king.png").expect("renamed");
    fs::remove_file(&king).expect("removed");
    desk.refuses_undo("king.png is gone");
}

/// Criteria 3 and 4: a trash that was emptied ends the step, and a file that cannot come back
/// leaves all of them there.
#[test]
fn req_editor_304_what_is_not_in_the_trash_cannot_come_back() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.session.name_of_asset(HERO);
    desk.delete(HERO);
    let trash = desk.folder.path().join("Trash");
    desk.use_trash(Folder::that_keeps());
    desk.refuses_undo("hero.png");
    assert_eq!(desk.trash().len(), 2);

    for file in fs::read_dir(&trash).expect("the trash").flatten() {
        fs::remove_file(file.path()).expect("removed");
    }
    desk.refuses_undo("is not in the trash any more");
    assert_eq!(desk.session.file_step_to_undo(), None);
}

/// Criterion 4: a write that fails leaves the files as they were, and the step can go again.
#[test]
fn req_editor_304_a_step_that_fails_can_go_again() {
    let mut desk = Desk::new();
    desk.session.name_of_asset(HERO);
    let before = desk.files();
    desk.move_to(HERO, "Content", "king.png").expect("renamed");
    desk.session.set_move_disk(Arc::new(FailingDisk {
        renames: vec![2],
        ..FailingDisk::default()
    }));
    desk.refuses_undo("king.png.vmeta");
    assert!(desk.undo());
    assert_eq!(desk.files(), before);

    // The way back fails too: no step knows the files then.
    desk.session.set_move_disk(Arc::new(FailingDisk {
        renames: vec![2, 3],
        ..FailingDisk::default()
    }));
    assert!(!desk.redo());
    assert_eq!(desk.session.file_step_to_redo(), None);
}

/// Criterion 5: another project has steps of its own.
#[test]
fn req_editor_304_the_steps_go_with_the_project() {
    let mut desk = Desk::new();
    desk.move_to(HERO, "Content", "king.png").expect("renamed");
    let project = desk.path("");
    desk.session.open_project(&project).expect("it opens");
    assert_eq!(desk.session.file_step_to_undo(), None);
}
