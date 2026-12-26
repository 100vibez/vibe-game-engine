//! REQ-EDITOR-299, criteria 2 to 5: choosing, showing, finding and saving the assets of a scene.

mod odd_names;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use glam::Vec3;
use tempfile::TempDir;
use vibe_assets::{vmeta_path_for, AssetTypeId, IdentityName, VMeta};
use vibe_renderer::{Mesh, MeshSource, Ray, Sprite};
use vibe_scene::{ComponentData, EntityData, SceneDocument};

use crate::project::ProjectState;
use crate::session::collider_preview::WireStatus;
use crate::session::{EditorSession, NoticeLevel, SaveOutcome};

const HERO: &str = "Content/hero.png";
const KING: &str = "Content/king.glb";

/// A session with a project that has a picture and a model, and with a scene open.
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
        let picture = image::RgbaImage::new(30, 12);
        picture.save(root.join(HERO)).expect("a picture");
        fs::write(root.join(KING), "no model").expect("a file");
        let preferences = folder.path().join("preferences.json");
        let mut session = EditorSession::with_preferences_path(preferences);
        session.open_project(&root).expect("the project opens");
        session.new_scene();
        Self { folder, session }
    }

    fn root(&self) -> PathBuf {
        self.folder.path().join("Shop")
    }

    /// The name with the identity that the file has on the disk.
    fn identity(&self, path: &str) -> String {
        let metadata = VMeta::load(vmeta_path_for(self.root().join(path)));
        let guid = metadata.expect("a .vmeta").guid;
        IdentityName::new(guid).with_hint(path).to_string()
    }

    fn move_asset(&self, from: &str, to: &str) {
        for end in ["", ".vmeta"] {
            let file = |name: &str| self.root().join(format!("{name}{end}"));
            fs::rename(file(from), file(to)).expect("moved");
        }
    }

    /// Reads the identities again and waits for them.
    fn follow_the_disk(&mut self) {
        self.session.read_identities_again();
        let end = Instant::now() + Duration::from_secs(20);
        while self.session.reads_identities() {
            assert!(Instant::now() < end, "the identities are read");
            self.session.update_background_work();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Adds an entity whose sprite shows `picture`.
    fn add_sprite(&mut self, name: &str, picture: &str) {
        let mut entity = EntityData::new(name);
        let sprite = Sprite {
            picture: Some(picture.to_owned()),
            ..Sprite::default()
        };
        let value = serde_json::to_value(sprite).expect("a sprite");
        entity
            .components
            .insert("Sprite".to_owned(), ComponentData(value));
        let scene = self.session.scenes.active_scene_mut().expect("a scene");
        scene.document_mut().entities.push(entity);
        scene.mark_dirty();
    }

    /// Whether a ray at the triangle hits it, and the wires of its collider are shown.
    fn finds_the_model(&mut self) -> bool {
        let end = Instant::now() + Duration::from_secs(20);
        while self.session.prepare_collider_previews() {
            assert!(Instant::now() < end, "the collider is made");
            std::thread::sleep(Duration::from_millis(2));
        }
        let status = &self.session.collider_previews()[0].status;
        let has_wires = matches!(status, WireStatus::Ready(edges) if edges.len() == 3);
        let ray = Ray::new(Vec3::new(2.2, 0.2, 5.0), Vec3::NEG_Z);
        let entities = self.session.visible_entities();
        let mut hits = entities
            .iter()
            .filter_map(|e| self.session.hit_mesh(&ray, e));
        has_wires && hits.any(|distance| (distance - 5.0).abs() < 1e-4)
    }

    /// Saves the scene to its file and gives the bytes.
    fn save(&mut self) -> String {
        let file = self.root().join("Content/Scenes/level.vscene");
        fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        let saved = self.session.save_active_scene_as(&file, Instant::now());
        if saved == SaveOutcome::Saving {
            self.session.wait_for_saves();
        }
        fs::read_to_string(&file).expect("the scene is saved")
    }
}

fn picture_of(text: &str, entity: &str) -> String {
    let scene: SceneDocument = serde_json::from_str(text).expect("a scene");
    let entity = scene.entities.iter().find(|found| found.name == entity);
    let sprite = &entity.expect("the entity").components["Sprite"].0;
    sprite["picture"].as_str().expect("a name").to_owned()
}

/// Criterion 5.
#[test]
fn req_editor_299_a_save_writes_identities_and_a_second_one_the_same_bytes() {
    let mut desk = Desk::new();
    fs::remove_file(vmeta_path_for(desk.root().join(HERO))).expect("no .vmeta");
    desk.add_sprite("Hero", HERO);
    desk.add_sprite("Ghost", "Content/gone.png");
    desk.session.take_notices();

    let first = desk.save();

    let name = desk.identity(HERO);
    assert_eq!(picture_of(&first, "Hero"), name, "its .vmeta was made");
    assert_eq!(picture_of(&first, "Ghost"), "Content/gone.png");
    let notices = desk.session.take_notices();
    let mut warnings = notices.iter().filter(|n| n.level == NoticeLevel::Warn);
    let warns = |n: &crate::session::Notice| {
        n.message.contains("'Content/gone.png' of 'Ghost'") && n.message.contains("level")
    };
    assert!(warnings.any(warns), "{notices:?}");
    assert!(desk.session.unsaved_scenes().is_empty());
    assert!(!desk.session.undo(), "a save is no step");
    assert_eq!(desk.save(), first);

    // The open scene has the identity now, though it was made with a path. So the next save
    // writes where the asset is, also when nothing told the editor of the move.
    desk.move_asset(HERO, "Content/heroine.png");
    let moved = desk.identity("Content/heroine.png");
    let scene = desk.session.scenes.active_scene().expect("a scene");
    assert!(!scene.is_dirty() && !scene.can_undo(), "it is no change");
    assert_eq!(picture_of(&desk.save(), "Hero"), moved);
    desk.add_sprite("Second", &name);
    assert_eq!(picture_of(&desk.save(), "Second"), moved);
}

/// A save that writes no file leaves the open scene as it was.
#[test]
fn req_editor_299_a_failed_save_leaves_the_names_of_the_open_scene() {
    let mut desk = Desk::new();
    desk.add_sprite("Hero", HERO);
    let in_the_way = desk.root().join("Content/level.vscene");
    fs::create_dir_all(in_the_way.join("folder")).expect("a folder");

    let now = Instant::now();
    let saved = desk.session.save_active_scene_as(&in_the_way, now);
    if saved == SaveOutcome::Saving {
        desk.session.wait_for_saves();
    }

    let scene = desk.session.scenes.active_scene().expect("a scene");
    assert!(scene.is_dirty());
    let text = serde_json::to_string(scene.document()).expect("a text");
    assert_eq!(picture_of(&text, "Hero"), HERO);
}

/// Criterion 5: the picture of a copy that came with the `.vmeta` of the first one keeps its
/// path, also when the editor does not know of the copy yet. The identity would name the first.
#[test]
fn req_editor_299_a_copy_with_the_vmeta_of_another_file_is_not_named_as_that_file() {
    const COPY: &str = "Content/copy.png";
    let mut desk = Desk::new();
    desk.add_sprite("Hero", HERO);
    desk.save();
    let hero = desk.identity(HERO);
    for end in ["", ".vmeta"] {
        let file = |name: &str| desk.root().join(format!("{name}{end}"));
        fs::copy(file(HERO), file(COPY)).expect("copied");
    }
    desk.add_sprite("Copy", COPY);
    desk.session.take_notices();

    let text = desk.save();

    assert_eq!(picture_of(&text, "Copy"), COPY);
    assert_eq!(picture_of(&text, "Hero"), hero, "it stays as it was");
    let notices = desk.session.take_notices();
    let warns = |n: &crate::session::Notice| n.message.contains("'Content/copy.png' of 'Copy'");
    assert!(notices.iter().any(warns), "{notices:?}");
}

/// A name that gives no asset does not have every save read all `.vmeta` files again.
#[test]
fn req_editor_299_a_missing_identity_is_no_reason_to_read_the_files_again() {
    let mut desk = Desk::new();
    let gone = "asset://guid/0f8fad5b-d9cb-469f-a165-70867728950e?path=Content/gone.png";
    desk.add_sprite("Ghost", gone);
    desk.follow_the_disk();
    let picture = image::RgbaImage::new(3, 3);
    let other = "Content/other.png";
    picture.save(desk.root().join(other)).expect("a picture");
    let kind = AssetTypeId::from(vibe_assets::AssetType::Texture);
    let metadata = VMeta::generate(kind);
    let new = IdentityName::new(metadata.guid).with_hint(other);
    let beside = vmeta_path_for(desk.root().join(other));
    metadata.save(beside).expect("a .vmeta");

    assert_eq!(picture_of(&desk.save(), "Ghost"), gone);

    let known = desk.session.asset_root().path_of(&new.to_string());
    assert!(known.is_err(), "the save has not read the new file");
    desk.follow_the_disk();
    let known = desk.session.asset_root().path_of(&new.to_string());
    assert_eq!(known.expect("the asset").as_str(), other);
}

/// Without a project no folder is looked through for an identity.
#[test]
fn req_editor_299_without_a_project_an_identity_gives_nothing() {
    let folder = TempDir::new().expect("a folder");
    let preferences = folder.path().join("preferences.json");
    let session = EditorSession::with_preferences_path(preferences);
    let table = session.asset_root().scan_identities();
    assert_eq!(table.expect("nothing to read"), None);
}

/// Criteria 2 and 3.
#[test]
fn req_editor_299_a_model_is_added_by_identity_and_shown_by_its_present_path() {
    let mut desk = Desk::new();
    let king = desk.root().join(KING);

    assert!(desk.session.add_model(&king, Vec3::ZERO));

    let name = desk.identity(KING);
    let model = |session: &EditorSession| {
        let document = session.active_document().expect("a scene");
        let entity = document.entities.iter().find(|e| e.name == "king")?;
        let mesh: Mesh = entity.get_component("Mesh")?.to_value().ok()?;
        match mesh.source {
            MeshSource::Asset(name) => Some(name),
            MeshSource::Primitive(_) => None,
        }
    };
    let source = Some(name.clone());
    assert_eq!(model(&desk.session), source);
    assert!(desk.session.undo());
    assert_eq!(model(&desk.session), None);
    assert!(desk.session.redo());
    assert_eq!(model(&desk.session), source);

    assert_eq!(desk.session.shown_asset(&name), Ok(KING.to_owned()));
    assert_eq!(desk.session.shown_asset(KING), Ok(KING.to_owned()));
    desk.move_asset(KING, "Content/queen.glb");
    desk.follow_the_disk();
    assert_eq!(
        desk.session.shown_asset(&name),
        Ok("Content/queen.glb".to_owned())
    );
    fs::remove_file(vmeta_path_for(desk.root().join("Content/queen.glb"))).expect("removed");
    desk.follow_the_disk();
    let missing = Err(format!("Missing {KING}"));
    assert_eq!(desk.session.shown_asset(&name), missing);
}

/// Criterion 4: the size of a sprite is found by path and by identity, and after a move. The
/// files on the disk are not looked at for a name until the identities are read again.
#[test]
fn req_editor_299_a_sprite_has_the_size_of_its_picture_by_path_and_by_identity() {
    let mut desk = Desk::new();
    let name = desk.identity(HERO);
    desk.add_sprite("Path", HERO);
    desk.add_sprite("Identity", &name);
    let sizes = |desk: &mut Desk| {
        let entities = desk.session.visible_entities();
        let rects = entities
            .iter()
            .map(|entity| desk.session.sprite_rect(entity));
        let widths = rects.map(|rect| {
            let corners = rect.expect("a sprite").corners;
            (corners[1] - corners[0]).length() / (corners[3] - corners[0]).length()
        });
        widths
            .map(|ratio| (ratio * 10.0).round())
            .collect::<Vec<_>>()
    };
    let before = sizes(&mut desk);
    assert_eq!(before.len(), 2);
    assert_eq!(before[0], before[1]);
    assert!(before[0] == 25.0 || before[0] == 4.0, "{before:?}");

    let changes = desk.session.identity_changes();
    let moved = Path::new("Content/heroine.png");
    desk.move_asset(HERO, &moved.to_string_lossy());
    desk.session.update_background_work();
    assert_eq!(desk.session.identity_changes(), changes, "nothing is read");
    desk.follow_the_disk();
    assert_eq!(desk.session.identity_changes(), changes + 1);
    assert_eq!(sizes(&mut desk)[1], before[1], "at its new place");
    desk.follow_the_disk();
    assert_eq!(
        desk.session.identity_changes(),
        changes + 1,
        "the same table"
    );
}

/// Criterion 4: a click and the preview of a collider find a model by its identity, also at the
/// place that it moved to.
#[test]
fn req_editor_299_a_click_and_a_collider_find_a_model_by_its_identity() {
    let mut desk = Desk::new();
    let model = desk.root().join("Content/shape.gltf");
    crate::session::collider_preview::model_tests::triangle(&model);
    let metadata = VMeta::generate(AssetTypeId::Mesh);
    metadata.save(vmeta_path_for(&model)).expect("a .vmeta");
    desk.follow_the_disk();
    assert!(desk.session.add_model(&model, Vec3::ZERO));
    let name = desk.identity("Content/shape.gltf");
    let document = desk.session.active_document_mut().expect("a scene");
    let entity = document.entities.last_mut().expect("the model");
    let id = entity.id;
    let collider = serde_json::json!({ "shape": { "ModelTriMesh": { "model": name } } });
    entity
        .components
        .insert("Collider".to_owned(), ComponentData(collider));
    desk.session.set_selection(vec![id]);

    assert!(desk.finds_the_model(), "where it was");
    desk.move_asset("Content/shape.gltf", "Content/form.gltf");
    desk.follow_the_disk();
    assert!(desk.finds_the_model(), "where it is");
}
