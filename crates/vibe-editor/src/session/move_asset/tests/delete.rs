//! REQ-EDITOR-302: deleting an asset in a session without a window. A folder is the trash.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use vibe_assets::vmeta_path_for;

use super::{scene_of, Desk, HERO};
use crate::session::move_asset::{DeletePlan, UserPlace};
use crate::session::{autosave_path, PlayState};
use crate::trash::{Trash, Trashed};

/// A trash in a folder.
#[derive(Default)]
pub(super) struct Folder {
    folder: PathBuf,
    puts: AtomicUsize,
    /// The number of the file that cannot go, from 1.
    fails_at: Option<usize>,
    /// Whether no file can come back.
    keeps: bool,
}

impl Folder {
    /// One from which no file can come back.
    pub(super) fn that_keeps() -> Self {
        Self {
            keeps: true,
            ..Self::default()
        }
    }
}

impl Trash for Folder {
    fn put(&self, file: &Path) -> io::Result<Trashed> {
        let number = self.puts.fetch_add(1, Ordering::Relaxed) + 1;
        if self.fails_at == Some(number) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let name = file.file_name().expect("a name").to_string_lossy();
        let is = self.folder.join(format!("{number} {name}"));
        fs::rename(file, &is)?;
        Ok(Trashed {
            was: file.to_owned(),
            is,
            record: None,
        })
    }

    fn take_back(&self, trashed: &Trashed) -> io::Result<()> {
        if self.keeps {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fs::rename(&trashed.is, &trashed.was)
    }
}

impl Desk {
    /// Has deleted files go to a folder beside the project, as `trash` does it.
    pub(super) fn use_trash(&mut self, trash: Folder) {
        let folder = self.folder.path().join("Trash");
        fs::create_dir_all(&folder).expect("a folder");
        self.session.set_trash(Arc::new(Folder { folder, ..trash }));
    }

    pub(super) fn plan_delete(&self, file: &str) -> Result<DeletePlan, String> {
        self.session.plan_delete(&self.path(file))
    }

    /// The names in the trash, with the number of each, in order.
    pub(super) fn trash(&self) -> Vec<String> {
        let files = fs::read_dir(self.folder.path().join("Trash")).expect("the trash");
        let name = |file: fs::DirEntry| file.file_name().to_string_lossy().into_owned();
        let mut names: Vec<_> = files.flatten().map(name).collect();
        names.sort();
        names
    }
}

/// The files that use the asset of `plan`, and where.
fn users(plan: &DeletePlan) -> Vec<(String, UserPlace)> {
    let users = plan.users().iter().map(|user| {
        let name = user.file.file_name().expect("a name").to_string_lossy();
        (name.into_owned(), user.place.clone())
    });
    users.collect()
}

/// Criteria 2 to 4: what uses the file is named, by its identity and by its path. The file goes
/// with its settings, and nothing else changes.
#[test]
fn req_editor_302_the_file_goes_with_its_settings() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    let name = desk.session.name_of_asset(HERO);
    for (file, picture) in [("ByIdentity", name.as_str()), ("ByPath", HERO)] {
        let scene = scene_of("Hero", picture).to_json().expect("the text");
        desk.write(&format!("Content/{file}.vscene"), &scene);
    }
    let text = format!("a = 'hero.png'\nb = \"hero.png.old\"\nc = \"{name}\"\n");
    desk.write("Content/list.toml", &text);
    // The new scenes get their settings now, and not after the deletion.
    desk.session.rescan_content();
    desk.session.select_asset(desk.path(HERO));
    let mut expected = desk.files();

    let plan = desk.plan_delete(HERO).expect("it can go");
    let entity = || UserPlace::Entity("Hero".to_owned());
    let expected_users = [
        ("ByIdentity.vscene".to_owned(), entity()),
        ("ByPath.vscene".to_owned(), entity()),
        ("list.toml".to_owned(), UserPlace::Line(1)),
        ("list.toml".to_owned(), UserPlace::Line(3)),
    ];
    assert_eq!(users(&plan), expected_users);
    assert_eq!(desk.files(), expected, "the plan only reads");

    let gone = desk.session.delete_asset(&plan).expect("deleted");
    let was: Vec<_> = gone.into_iter().map(|one| one.was).collect();
    let settings = vmeta_path_for(desk.path(HERO));
    assert_eq!(was, [desk.path(HERO), settings.clone()]);
    expected.remove(&desk.path(HERO));
    expected.remove(&settings);
    assert_eq!(desk.files(), expected);
    assert_eq!(desk.trash(), ["1 hero.png", "2 hero.png.vmeta"]);
    assert_eq!(desk.session.selected_asset_path, None);
    assert!(desk.session.asset_root().path_of(&name).is_err());
}

/// Criterion 3: the files that only the model uses go too. One that another model, or a scene,
/// uses stays.
#[test]
fn req_editor_302_a_model_takes_what_nothing_else_uses() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.with_models();
    let cart = "Content/Models/cart.gltf";
    let names = |plan: &DeletePlan| {
        let names = plan.along().iter().map(|file| file.file_name());
        let names = names.map(|name| name.expect("a name").to_string_lossy().into_owned());
        names.collect::<Vec<_>>()
    };
    let plan = desk.plan_delete(cart).expect("it can go");
    assert_eq!(names(&plan), ["wood ä.png", "wheel.bin"]);

    let scene = scene_of("Sign", "Content/Models/own files/wood ä.png");
    let scene = scene.to_json().expect("the text");
    desk.write("Content/Room.vscene", &scene);
    let plan = desk.plan_delete(cart).expect("it can go");
    assert_eq!(names(&plan), ["wheel.bin"]);
    assert_eq!(users(&plan), [], "the scene keeps its picture");
    desk.session.delete_asset(&plan).expect("deleted");
    assert!(!desk.path(cart).exists() && !desk.path("Content/Models/wheel.bin").exists());
    assert_eq!(desk.read_by("Content/Models/barrow.gltf"), ["both", "rust"]);
    assert!(desk.path("Content/Models/own files/wood ä.png").is_file());

    // A picture is used by the models that link to it.
    let plan = desk.plan_delete("Content/Shared/rust.png");
    let link = ("barrow.gltf".to_owned(), UserPlace::Link);
    assert_eq!(users(&plan.expect("it can go")), [link]);
}

/// Criteria 2 and 3: a broken model can be deleted, and is named for another file.
#[test]
fn req_editor_302_a_model_that_cannot_be_read_can_go() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.write("Content/broken.gltf", "no model");
    let plan = desk.plan_delete(HERO).expect("it can go");
    let users = users(&plan);
    assert!(matches!(&users[..], [(file, UserPlace::Unreadable(_))] if file == "broken.gltf"));
    let plan = desk.plan_delete("Content/broken.gltf").expect("it can go");
    assert!(plan.users().is_empty() && plan.along().is_empty());
    desk.session.delete_asset(&plan).expect("deleted");
}

/// Criteria 2, 3 and 5: the start scene is named as such, its recovery copy goes too, and it is
/// not deleted while it is open.
#[test]
fn req_editor_302_a_scene_goes_once_it_is_closed() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    let room = desk.path("Content/Room.vscene");
    let scene = scene_of("Hero", HERO).to_json().expect("the text");
    desk.write("Content/Room.vscene", &scene);
    let project = desk.session.project.as_mut().expect("a project");
    project.descriptor.startup.default_scene = Some("Room.vscene".to_owned());
    let start = project.file.file_name().expect("a name").to_owned();

    let plan = desk.plan_delete("Content/Room.vscene").expect("it can go");
    let start = (start.to_string_lossy().into_owned(), UserPlace::StartScene);
    assert_eq!(users(&plan), [start]);
    desk.session.open_scene(&room);
    let refused = desk.plan_delete("Content/Room.vscene");
    assert_eq!(refused, Err("The scene is open. Close it first".to_owned()));
    assert_eq!(desk.session.delete_asset(&plan), None);
    assert!(room.is_file() && desk.trash().is_empty());

    let tab = desk.session.scenes.active_scene().expect("a tab").tab_id();
    desk.session.close_scene(tab);
    // Closing drops the copy. One that an editor left when it crashed is still there.
    fs::write(autosave_path(&room), "changes").expect("a file");
    let gone = desk.session.delete_asset(&plan).expect("deleted");
    assert!(gone.iter().any(|one| one.was == autosave_path(&room)));
    assert!(!room.exists());
}

/// Criterion 5: each refusal says why, and nothing goes.
#[test]
fn req_editor_302_a_deletion_that_is_refused_changes_nothing() {
    let mut desk = Desk::new();
    desk.use_trash(Folder::default());
    desk.write("Content/notes.txt", "notes");
    desk.write("outside.png", "outside");
    let before = desk.files();
    for (file, why) in [
        ("Content/gone.png", "gone"),
        ("Content/Art", "folder"),
        ("Content/notes.txt", "not an asset"),
        ("outside.png", "outside of the content"),
    ] {
        let refused = desk.plan_delete(file).expect_err(file);
        assert!(refused.contains(why), "{file}: {refused}");
    }
    let plan = desk.plan_delete(HERO).expect("it can go");
    desk.session.play_state = PlayState::Playing;
    assert_eq!(desk.session.delete_asset(&plan), None);
    desk.session.play_state = PlayState::Editing;
    assert_eq!(desk.files(), before);

    // Something new uses it since the question.
    desk.write("Content/late.toml", "a = \"hero.png\"\n");
    assert_eq!(desk.session.delete_asset(&plan), None);
    assert!(desk.path(HERO).is_file() && desk.trash().is_empty());
}

/// Criterion 6: when a file cannot go, those that went come back. One that cannot is named with
/// the place where it is.
#[test]
fn req_editor_302_a_deletion_that_fails_puts_the_files_back() {
    let mut desk = Desk::new();
    let name = desk.session.name_of_asset(HERO);
    let before = desk.files();
    let plan = desk.plan_delete(HERO).expect("it can go");
    for file in [1, 2] {
        desk.use_trash(Folder {
            fails_at: Some(file),
            ..Folder::default()
        });
        assert_eq!(desk.session.delete_asset(&plan), None);
        assert_eq!(desk.files(), before, "file {file}");
        let found = desk.session.asset_root().path_of(&name);
        assert_eq!(found.expect("the asset").as_str(), HERO);
    }
    desk.use_trash(Folder {
        fails_at: Some(2),
        keeps: true,
        ..Folder::default()
    });
    assert_eq!(desk.session.delete_asset(&plan), None);
    let told = desk.session.latest_notice().expect("a notice");
    let place = "Content/hero.png is at ";
    assert!(told.message.contains(place) && told.message.contains("1 hero.png"));
}
