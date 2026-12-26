//! REQ-ASSET-014, criterion 13: which file keeps an identity that several have.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_assets::{vmeta_path_for, AssetGuid, AssetTypeId, IdentityName, VMeta};

use crate::project::ProjectState;
use crate::session::{EditorSession, NoticeLevel};

const HERO: &str = "Content/hero.png";
/// Before the first one in the order of the names, so that the order decides nothing.
const COPY: &str = "Content/a copy.png";

struct Desk {
    folder: TempDir,
    session: EditorSession,
}

impl Desk {
    /// A project with one picture, which is not open yet.
    fn new() -> Self {
        let folder = TempDir::new().expect("a folder");
        let root = folder.path().join("Shop");
        fs::create_dir_all(&root).expect("a folder");
        ProjectState::create(&root, "Shop").expect("a project");
        let preferences = folder.path().join("preferences.json");
        let session = EditorSession::with_preferences_path(preferences);
        let desk = Self { folder, session };
        let picture = image::RgbaImage::new(4, 4);
        picture.save(desk.path(HERO)).expect("a picture");
        let metadata = VMeta::generate(AssetTypeId::Texture2D);
        let beside = vmeta_path_for(desk.path(HERO));
        metadata.save(beside).expect("a .vmeta");
        desk
    }

    fn path(&self, file: &str) -> PathBuf {
        self.folder.path().join("Shop").join(file)
    }

    fn open(&mut self) {
        let root = self.path("");
        self.session.open_project(&root).expect("the project opens");
    }

    fn text_beside(&self, file: &str) -> String {
        fs::read_to_string(vmeta_path_for(self.path(file))).expect("a .vmeta")
    }

    fn guid(&self, file: &str) -> AssetGuid {
        VMeta::from_json(&self.text_beside(file))
            .expect("a .vmeta")
            .guid
    }

    /// Copies a file with its `.vmeta`, as a file manager does.
    fn copy(&self, from: &str, to: &str) {
        let (from, to) = (self.path(from), self.path(to));
        fs::copy(vmeta_path_for(&from), vmeta_path_for(&to)).expect("copied");
        fs::copy(from, to).expect("copied");
    }

    /// Writes a scene that names the picture with `guid` by the path `path`.
    fn write_scene(&self, file: &str, guid: AssetGuid, path: &str) {
        let name = IdentityName::new(guid).with_hint(path).to_string();
        let mut scene = vibe_scene::SceneDocument::new("Room");
        let mut entity = vibe_scene::EntityData::new("Hero");
        let sprite = serde_json::json!({ "picture": name });
        let sprite = vibe_scene::ComponentData(sprite);
        entity.components.insert("Sprite".to_owned(), sprite);
        scene.entities.push(entity);
        fs::write(self.path(file), scene.to_json().expect("the text")).expect("written");
    }

    /// Does what the editor does when its window gets the focus, until all is read.
    fn come_back(&mut self) {
        self.session.read_identities_again();
        let end = Instant::now() + Duration::from_secs(20);
        while self.session.reads_identities() {
            assert!(Instant::now() < end, "the identities are read");
            self.session.update_background_work();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The lines about identities in the Console since the last call, warnings first.
    fn told(&mut self) -> [Vec<String>; 2] {
        let notices = self.session.take_notices();
        [NoticeLevel::Warn, NoticeLevel::Error].map(|level| {
            let of_level = notices.iter().filter(|notice| notice.level == level);
            let lines = of_level.map(|notice| notice.message.clone());
            let ours = lines.filter(|line| line.starts_with("Asset identities"));
            ours.collect()
        })
    }

    /// The path that the open project gives for an identity.
    fn found(&self, guid: AssetGuid) -> Option<String> {
        let name = IdentityName::new(guid).to_string();
        let path = self.session.asset_root().path_of(&name).ok()?;
        Some(path.as_str().to_owned())
    }
}

/// The file that the open project knew keeps the identity, whatever a scene says. The other one
/// gets its own, and no other byte of its `.vmeta` changes.
#[test]
fn req_asset_014_the_file_that_the_project_knew_keeps_its_identity() {
    let mut desk = Desk::new();
    let guid = desk.guid(HERO);
    desk.write_scene("Content/Room.vscene", guid, COPY);
    desk.open();
    let before = desk.text_beside(HERO);
    desk.session.take_notices();
    desk.copy(HERO, COPY);
    desk.copy(HERO, "Content/hero 2.png");
    desk.come_back();

    assert_eq!(desk.text_beside(HERO), before);
    let new = desk.guid(COPY);
    assert_ne!(new, guid);
    let expected = before.replace(&guid.to_string(), &new.to_string());
    assert_eq!(desk.text_beside(COPY), expected);
    assert_ne!(desk.guid("Content/hero 2.png"), new);
    assert_eq!(desk.found(guid).as_deref(), Some(HERO));
    assert_eq!(desk.found(new).as_deref(), Some(COPY));
    let [warnings, errors] = desk.told();
    assert_eq!(errors, [""; 0]);
    assert_eq!(warnings.len(), 2);
    assert_eq!(
        warnings[0],
        "Asset identities: 'Content/hero.png' and 'Content/a copy.png' had one identity. \
         'Content/hero.png' keeps it: the project had it there before. \
         'Content/a copy.png' has a new one"
    );

    desk.come_back();
    assert_eq!(desk.told(), [vec![], Vec::<String>::new()], "all is well");
}

/// A copy that is made while the thread of the opening still reads: the table that the project
/// has is that with the copy, and the next reading finds nothing new.
#[test]
fn req_asset_014_a_copy_made_while_the_project_is_read_gets_its_own_identity() {
    let mut desk = Desk::new();
    let guid = desk.guid(HERO);
    desk.open();
    desk.copy(HERO, COPY);
    crate::asset_names::read_again(desk.session.asset_root());
    desk.come_back();
    assert_eq!(desk.guid(HERO), guid);
    assert_ne!(desk.guid(COPY), guid);
    assert_eq!(desk.found(guid).as_deref(), Some(HERO));
}

/// When a project opens, the file whose path the scenes name keeps the identity.
#[test]
fn req_asset_014_the_file_that_the_scenes_name_keeps_its_identity() {
    let mut desk = Desk::new();
    let guid = desk.guid(HERO);
    desk.copy(HERO, COPY);
    desk.write_scene("Content/Room.vscene", guid, HERO);
    desk.open();
    assert_eq!(desk.guid(HERO), guid);
    assert_ne!(desk.guid(COPY), guid);
    assert_eq!(desk.found(guid).as_deref(), Some(HERO));
    let [warnings, errors] = desk.told();
    assert_eq!((warnings.len(), errors.len()), (1, 0));
    assert!(warnings[0].contains("'Content/hero.png' keeps it: scenes name it by this path"));
}

/// When nothing decides, no file changes, and the error names both, also when the content is
/// read again. A scene that names one of them decides it later.
#[test]
fn req_asset_014_an_undecided_identity_stays_an_error() {
    let mut desk = Desk::new();
    let guid = desk.guid(HERO);
    desk.copy(HERO, COPY);
    let both = [("Content/One.vscene", HERO), ("Content/Two.vscene", COPY)];
    for (scene, path) in both {
        desk.write_scene(scene, guid, path);
    }
    desk.open();
    for _ in 0..2 {
        let [warnings, errors] = desk.told();
        assert_eq!((warnings.len(), errors.len()), (0, 1));
        assert!(errors[0].contains("hero.png") && errors[0].contains("a copy.png"));
        assert_eq!([desk.guid(HERO), desk.guid(COPY)], [guid; 2]);
        desk.session.rescan_content();
    }
    fs::remove_file(desk.path("Content/Two.vscene")).expect("removed");
    desk.told();
    desk.session.rescan_content();
    assert_eq!(desk.told().map(|lines| lines.len()), [1, 0]);
    assert_eq!(desk.guid(HERO), guid);
}

/// A file that moved is no copy: it keeps its identity.
#[test]
fn req_asset_014_a_moved_file_keeps_its_identity() {
    let mut desk = Desk::new();
    let guid = desk.guid(HERO);
    desk.open();
    desk.session.take_notices();
    desk.copy(HERO, COPY);
    fs::remove_file(desk.path(HERO)).expect("removed");
    fs::remove_file(vmeta_path_for(desk.path(HERO))).expect("removed");
    desk.come_back();
    assert_eq!(desk.guid(COPY), guid);
    assert_eq!(desk.found(guid).as_deref(), Some(COPY));
    assert_eq!(desk.told(), [vec![], Vec::<String>::new()]);
}

/// A `.vmeta` that cannot be written leaves the error, with the reason.
#[cfg(unix)]
#[test]
fn req_asset_014_a_copy_that_cannot_be_written_is_told() {
    let mut desk = Desk::new();
    desk.open();
    desk.session.take_notices();
    desk.copy(HERO, COPY);
    let beside = vmeta_path_for(desk.path(COPY));
    let mut permissions = fs::metadata(&beside).expect("a file").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&beside, permissions).expect("set");
    if fs::OpenOptions::new().append(true).open(&beside).is_ok() {
        // The user of the system who may write everything.
        return;
    }
    desk.come_back();
    let [warnings, errors] = desk.told();
    assert_eq!((warnings.len(), errors.len()), (0, 2), "{errors:?}");
    assert!(errors[0].contains("'Content/a copy.png' gets no identity of its own"));
}

/// A picture and its `.vmeta` are both links to those of another one. Writing a new identity
/// through the link would take it from the original.
#[cfg(unix)]
#[test]
fn req_asset_014_a_repair_does_not_write_through_a_link() {
    let mut desk = Desk::new();
    let link = |from: PathBuf, at: PathBuf| std::os::unix::fs::symlink(from, at).expect("linked");
    link(desk.path(HERO), desk.path(COPY));
    link(
        vmeta_path_for(desk.path(HERO)),
        vmeta_path_for(desk.path(COPY)),
    );
    let before = desk.text_beside(HERO);
    desk.write_scene("Content/Room.vscene", desk.guid(HERO), HERO);
    desk.open();
    assert_eq!(desk.text_beside(HERO), before);
    assert!(desk.session.asset_registry.is_some());
}
