//! The picture of the viewport finds assets by identity (REQ-EDITOR-299, criterion 4).

use std::fs;
use std::time::{Duration, Instant};

use glam::Vec3;
use tempfile::TempDir;
use vibe_assets::{vmeta_path_for, AssetTypeId, VMeta};
use vibe_editor::session::EditorSession;
use vibe_editor::shell::EditorShell;
use vibe_engine::renderer::{DirectionalLight, Mesh};
use vibe_scene::{SceneBuilderExt, SceneDocument};

use super::assert_same_picture;
use crate::support::demo::{self, MODEL};
use crate::support::viewport::{differing, shell_with, Viewport};

/// A sun and the model of the project, named by `name`.
fn scene_with(name: &str) -> SceneDocument {
    let mut scene = SceneDocument::new("Panel");
    let sun = DirectionalLight {
        direction: Vec3::new(-0.5, -1.0, -0.6).normalize(),
        intensity: 2.5,
        ..Default::default()
    };
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    let panel = scene.spawn("Panel");
    panel.component("Mesh", &Mesh::asset(name)).build();
    scene
}

fn follow_the_disk(session: &mut EditorSession) {
    session.read_identities_again();
    let end = Instant::now() + Duration::from_secs(20);
    while session.background_work_runs() {
        assert!(Instant::now() < end, "the identities are read");
        session.update_background_work();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn req_editor_299_the_picture_is_the_same_by_path_and_by_identity_and_after_a_move() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    // The model is not in the content folder, where the editor makes the `.vmeta` files.
    let metadata = vmeta_path_for(session.asset_folder().join(MODEL));
    let made = VMeta::generate(AssetTypeId::Mesh);
    made.save(&metadata).expect("a .vmeta");
    follow_the_disk(&mut session);
    let name = session.name_of_asset(MODEL);
    assert!(name.starts_with("asset://guid/"), "{name}");
    let mut shell = shell_with(session, scene_with(MODEL));
    let (by_path, _) = Viewport::new().settle(&mut shell);

    // No `.vmeta` is read for a picture: with one that nobody can read it is the same.
    let kept = fs::read(&metadata).expect("the .vmeta");
    fs::write(&metadata, "damaged").expect("written");
    *shell.session.active_document_mut().expect("a scene") = scene_with(&name);
    let mut viewport = Viewport::new();
    let (by_identity, _) = viewport.settle(&mut shell);
    assert_same_picture(&by_identity, &by_path);

    // When the identities are read again, nothing has that of the model.
    follow_the_disk(&mut shell.session);
    let (missing, _) = viewport.settle(&mut shell);
    assert!(differing(&missing, &by_path) > 500, "the model is gone");

    // It comes back in the same viewport, at another place.
    let folder = shell.session.asset_folder();
    fs::rename(folder.join(MODEL), folder.join("models/moved.gltf")).expect("moved");
    fs::remove_file(&metadata).expect("removed");
    fs::write(vmeta_path_for(folder.join("models/moved.gltf")), kept).expect("written");
    follow_the_disk(&mut shell.session);
    let (moved, _) = viewport.settle(&mut shell);
    assert_same_picture(&moved, &by_path);
}

#[test]
fn req_editor_299_the_outline_is_the_same_by_path_and_by_identity_and_after_a_move() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    let folder = session.asset_folder();
    let made = VMeta::generate(AssetTypeId::Mesh);
    let metadata = vmeta_path_for(folder.join(MODEL));
    made.save(&metadata).expect("a .vmeta");
    follow_the_disk(&mut session);
    let name = session.name_of_asset(MODEL);
    let mut shell = shell_with(session, scene_with(MODEL));
    let plain = Viewport::new().render(&mut shell);
    let outlined = |shell: &mut EditorShell, name: &str| {
        let scene = scene_with(name);
        let panel = scene.find_entity_by_name("Panel").expect("the model").id;
        *shell.session.active_document_mut().expect("a scene") = scene;
        shell.session.set_selection(vec![panel]);
        Viewport::new().render(shell)
    };
    let by_path = outlined(&mut shell, MODEL);
    assert!(differing(&by_path, &plain) > 100, "there is an outline");
    assert_same_picture(&outlined(&mut shell, &name), &by_path);

    fs::rename(folder.join(MODEL), folder.join("models/moved.gltf")).expect("moved");
    let beside = vmeta_path_for(folder.join("models/moved.gltf"));
    fs::rename(&metadata, beside).expect("moved");
    follow_the_disk(&mut shell.session);
    assert_same_picture(&outlined(&mut shell, &name), &by_path);
}
