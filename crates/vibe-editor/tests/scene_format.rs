//! What the editor writes into a scene is what a game reads: REQ-SCENE-010 to REQ-SCENE-013.
//!
//! Every test drives an [`EditorSession`] without a window, on a project in a temporary
//! directory. The tests that say "spawns" save the scene to a file, load the file and spawn
//! it into a `World`, as a game does.

use std::path::{Path, PathBuf};
use std::time::Instant;

use glam::Vec3;
use serde_json::{json, Value};
use tempfile::TempDir;
use vibe_core::World;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NewEntity, NoticeLevel, SaveOutcome};
use vibe_renderer::{Material, Mesh, MeshSource, PrimitiveType};
use vibe_scene::{EntityData, EntityIdMap, SceneBuilderExt, SceneDocument, SceneSpawner};

/// The model of these tests, as the Assets pane names it: a full path inside the project.
fn model_in(root: &Path) -> PathBuf {
    root.join("Content").join("Models").join("robot.glb")
}

/// A session with the project `name` of `dir` open and one empty scene.
fn session_in(dir: &TempDir, name: &str) -> (EditorSession, PathBuf) {
    let root = dir.path().join(name);
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session =
        EditorSession::with_preferences_path(dir.path().join(name).join("preferences.json"));
    session.open_project(&root).expect("project opens");
    session.new_scene();
    (session, root)
}

fn entity(session: &EditorSession, name: &str) -> EntityData {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .find(|entity| entity.name == name)
        .unwrap_or_else(|| panic!("no entity '{name}'"))
        .clone()
}

fn component(session: &EditorSession, name: &str, component: &str) -> Value {
    let entity = entity(session, name);
    let data = entity
        .components
        .get(component)
        .unwrap_or_else(|| panic!("'{name}' has no {component}"));
    serde_json::to_value(data).expect("component data as JSON")
}

/// A scene that was saved by the session, loaded from its file and spawned, as in a game.
struct Spawned {
    world: World,
    ids: EntityIdMap,
    document: SceneDocument,
}

impl Spawned {
    /// Saves the active scene of `session` to `path`, loads the file and spawns it.
    fn from_saved(session: &mut EditorSession, path: &Path) -> Self {
        assert!(matches!(
            session.save_active_scene_as(path, Instant::now()),
            SaveOutcome::Saved
        ));
        let document = SceneDocument::load(path).expect("the saved scene loads");
        let mut world = World::new();
        SceneSpawner::spawn(&mut world, &document).expect("the saved scene spawns");
        let ids = world.resource::<EntityIdMap>().clone();
        Self {
            world,
            ids,
            document,
        }
    }

    fn mesh(&self, name: &str) -> Option<&Mesh> {
        self.world.get::<Mesh>(self.ids.get_entity(self.id(name))?)
    }

    fn material(&self, name: &str) -> Option<&Material> {
        self.world
            .get::<Material>(self.ids.get_entity(self.id(name))?)
    }

    fn id(&self, name: &str) -> uuid::Uuid {
        self.document
            .entities
            .iter()
            .find(|entity| entity.name == name)
            .unwrap_or_else(|| panic!("no entity '{name}' in the file"))
            .id
    }
}

fn has_warning(session: &mut EditorSession, text: &str) -> bool {
    session
        .take_notices()
        .iter()
        .any(|notice| notice.level == NoticeLevel::Warn && notice.message.contains(text))
}

// --- REQ-SCENE-010 --------------------------------------------------------------------------

#[test]
fn req_scene_010_a_dropped_model_spawns_as_an_asset_mesh() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, root) = session_in(&dir, "demo");

    assert!(session.add_model(&model_in(&root), Vec3::new(1.0, 0.0, 2.0)));
    let mesh = component(&session, "robot", "Mesh");
    assert_eq!(
        mesh["source"],
        json!({ "Asset": "Content/Models/robot.glb" })
    );
    assert!(mesh.get("path").is_none());

    let game = Spawned::from_saved(&mut session, &root.join("level.scene.json"));
    let mesh = game.mesh("robot").expect("a Mesh is spawned");
    assert!(matches!(&mesh.source, MeshSource::Asset(path) if path == "Content/Models/robot.glb"));

    assert!(session.undo());
    assert!(session
        .active_document()
        .expect("a scene is active")
        .entities
        .is_empty());
}

// --- REQ-SCENE-011 --------------------------------------------------------------------------

#[test]
fn req_scene_011_the_path_is_relative_to_the_project_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, root) = session_in(&dir, "demo");

    assert!(session.add_model(&model_in(&root), Vec3::ZERO));
    let mesh = component(&session, "robot", "Mesh");
    let path = mesh["source"]["Asset"].as_str().expect("a path");
    assert_eq!(path, "Content/Models/robot.glb");
    assert!(!path.starts_with('/') && !path.contains('\\') && !path.contains(':'));
    assert!(Path::new(path)
        .components()
        .all(|part| part.as_os_str() != ".."));
    assert_eq!(entity(&session, "robot").name, "robot");
}

#[test]
fn req_scene_011_a_copy_of_the_project_names_the_same_path() {
    let dir = TempDir::new().expect("temp dir");
    let (mut first, first_root) = session_in(&dir, "demo");
    let (mut second, second_root) = session_in(&dir, "copy-of-demo");

    assert!(first.add_model(&model_in(&first_root), Vec3::ZERO));
    assert!(second.add_model(&model_in(&second_root), Vec3::ZERO));
    assert_eq!(
        component(&first, "robot", "Mesh"),
        component(&second, "robot", "Mesh")
    );
}

#[test]
fn req_scene_011_a_file_outside_the_project_is_refused() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, root) = session_in(&dir, "demo");
    session.take_notices();

    let outside = dir.path().join("elsewhere").join("robot.glb");
    assert!(!session.add_model(&outside, Vec3::ZERO));
    assert!(has_warning(&mut session, "not inside the project folder"));

    let through_parent = root.join("..").join("elsewhere").join("robot.glb");
    assert!(!session.add_model(&through_parent, Vec3::ZERO));
    assert!(has_warning(&mut session, "not inside the project folder"));

    assert!(!session.add_model(Path::new("Content/robot.glb"), Vec3::ZERO));
    assert!(has_warning(&mut session, "not inside the project folder"));
    assert!(session
        .active_document()
        .expect("a scene is active")
        .entities
        .is_empty());
}

#[test]
fn req_scene_011_without_a_project_no_model_is_added() {
    let dir = TempDir::new().expect("temp dir");
    let mut session =
        EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"));
    session.new_scene();
    session.take_notices();

    assert!(!session.add_model(&dir.path().join("robot.glb"), Vec3::ZERO));
    assert!(has_warning(&mut session, "no project is open"));
}

// --- REQ-SCENE-012 --------------------------------------------------------------------------

#[test]
fn req_scene_012_a_dropped_model_has_no_material() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, root) = session_in(&dir, "demo");

    assert!(session.add_model(&model_in(&root), Vec3::ZERO));
    let robot = entity(&session, "robot");
    assert!(robot.components.contains_key("Mesh"));
    assert!(!robot.components.contains_key("Material"));

    let game = Spawned::from_saved(&mut session, &root.join("level.scene.json"));
    assert!(game.mesh("robot").is_some());
    assert!(game.material("robot").is_none());
}

#[test]
fn req_scene_012_a_material_in_the_file_is_kept() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, root) = session_in(&dir, "demo");
    let path = root.join("level.scene.json");

    let mut written = SceneDocument::new("level");
    written
        .spawn("robot")
        .mesh_asset("Content/Models/robot.glb")
        .color([1.0, 0.2, 0.2, 1.0])
        .build();
    written.save(&path).expect("the scene is written");
    let material = serde_json::to_value(&written.entities[0].components["Material"])
        .expect("component data as JSON");

    assert!(session.open_scene(&path), "the scene opens");
    assert!(
        session.create_entity("Marker"),
        "a change, so that Save writes"
    );
    assert!(matches!(
        session.save_active_scene(Instant::now()),
        SaveOutcome::Saved
    ));

    let saved = SceneDocument::load(&path).expect("the saved scene loads");
    let robot = saved
        .entities
        .iter()
        .find(|entity| entity.name == "robot")
        .expect("robot is in the file");
    assert_eq!(
        serde_json::to_value(&robot.components["Material"]).expect("component data as JSON"),
        material
    );
}

// --- REQ-SCENE-013 --------------------------------------------------------------------------

#[test]
fn req_scene_013_the_shapes_have_the_components_of_the_scene_builder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _root) = session_in(&dir, "demo");
    let mut built = SceneDocument::new("built");
    built.spawn_cube().build();
    built.spawn_plane().build();
    built.spawn_sphere().build();

    for (kind, name) in [
        (NewEntity::Cube, "Cube"),
        (NewEntity::Plane, "Plane"),
        (NewEntity::Sphere, "Sphere"),
    ] {
        assert!(session.create(kind));
        let from_builder = built
            .entities
            .iter()
            .find(|entity| entity.name == name)
            .expect("the builder made the shape");
        for part in ["Mesh", "Material"] {
            assert_eq!(
                component(&session, name, part),
                serde_json::to_value(&from_builder.components[part]).expect("JSON"),
                "{part} of {name}"
            );
        }
        assert_eq!(entity(&session, name).components.len(), 2, "{name}");
    }
}

#[test]
fn req_scene_013_the_shapes_spawn_with_a_mesh_and_a_material() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, root) = session_in(&dir, "demo");
    for kind in [NewEntity::Cube, NewEntity::Plane, NewEntity::Sphere] {
        assert!(session.create(kind));
    }

    let game = Spawned::from_saved(&mut session, &root.join("level.scene.json"));
    let source = |name: &str| {
        assert!(game.material(name).is_some(), "{name} has a Material");
        &game
            .mesh(name)
            .unwrap_or_else(|| panic!("{name} has a Mesh"))
            .source
    };
    assert!(matches!(
        source("Cube"),
        MeshSource::Primitive(PrimitiveType::Cube)
    ));
    assert!(matches!(
        source("Plane"),
        MeshSource::Primitive(PrimitiveType::Plane)
    ));
    assert!(matches!(
        source("Sphere"),
        MeshSource::Primitive(PrimitiveType::Sphere { .. })
    ));
}

#[test]
fn req_scene_013_an_empty_entity_has_no_components() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _root) = session_in(&dir, "demo");

    assert!(session.create(NewEntity::Empty));
    assert!(entity(&session, "New Entity").components.is_empty());
}

#[test]
fn req_scene_013_one_undo_removes_the_shape_with_its_components() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _root) = session_in(&dir, "demo");

    assert!(session.create(NewEntity::Sphere));
    assert!(session.undo());
    assert!(session
        .active_document()
        .expect("a scene is active")
        .entities
        .is_empty());
    assert!(session.redo());
    assert_eq!(entity(&session, "Sphere").components.len(), 2);
}
