//! The picture of the viewport, drawn with no window: the scene as the engine draws it
//! (REQ-EDITOR-068), with the render settings of the project (REQ-EDITOR-095), the place of
//! each entity (REQ-EDITOR-069), scenes that are large (REQ-EDITOR-070), what is drawn over
//! the scene (REQ-EDITOR-071), and the projection, the view mode and the counts of the
//! picture (REQ-EDITOR-144 to REQ-EDITOR-146).
//!
//! The picture that a game draws is that of `HeadlessRenderer`, with a camera in the scene
//! where the editor's camera is.

mod overlays;
mod placement;
mod view;

use glam::{Quat, Vec3};
use image::RgbaImage;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, NewEntity, NoticeLevel};
use vibe_editor::shell::EditorShell;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Camera, DirectionalLight, Mesh, MeshSource, RenderChoices};
use vibe_scene::{ComponentData, EntityData, SceneBuilderExt, SceneDocument};

use crate::support::demo::{self, matte};
use crate::support::viewport::{differing, save, shell_with, Viewport, SIZE};
use crate::support::{project, session};

/// A shell with `scene` open and no grid, so that its picture is that of the scene alone.
fn shell(dir: &TempDir, scene: SceneDocument) -> EditorShell {
    let mut session = session(dir);
    session.show_grid = false;
    shell_with(session, scene)
}

/// The picture that a game draws of the active scene after `frames` pictures, from a camera
/// of the scene with the values of the editor's camera, with the render settings of the
/// viewport.
fn picture_of_a_game(session: &EditorSession, frames: u32) -> RgbaImage {
    let mut scene = session.active_document().expect("a scene is open").clone();
    let folder = session.asset_folder();
    for entity in &mut scene.entities {
        entity.components.remove("Camera");
        // The headless renderer reads files from the working directory.
        let Some(data) = entity.components.get_mut("Mesh") else {
            continue;
        };
        let mesh: Mesh = data.to_value().expect("a mesh");
        if let MeshSource::Asset(path) = mesh.source {
            let path = folder.join(path).to_string_lossy().into_owned();
            *data = ComponentData::from_value(&Mesh::asset(path)).expect("a mesh");
        }
    }
    // In perspective or orthographic projection (REQ-EDITOR-144).
    let view = &session.camera;
    let camera = Camera {
        projection: view.lens().projection,
        ..Default::default()
    };
    let place = scene.spawn("Editor").position_vec(view.position());
    place.rotation(view.rotation()).camera(camera).build();
    let [width, height] = SIZE;
    crate::support::gpu_driver::keep_driver_loaded();
    let (config, _) = session.viewport_render();
    HeadlessRenderer::new(scene, config, width, height)
        .expect("a renderer")
        .render(frames)
        .expect("a picture")
}

/// Fails when more than 0.5 % of the pixels differ by more than 2 levels in a channel.
fn assert_same_picture(viewport: &RgbaImage, game: &RgbaImage) {
    assert_eq!(viewport.dimensions(), game.dimensions());
    let is_far = |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| {
        a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 2)
    };
    let pixels = viewport.pixels().zip(game.pixels());
    let far = pixels.filter(is_far).count();
    let limit = viewport.pixels().count() / 200;
    if far > limit {
        save("failed_viewport", viewport);
        save("failed_game", game);
    }
    assert!(far <= limit, "{far} pixels are not those of the game");
}

/// Fails unless `picture` is what a viewport that was just made draws of the same state.
fn assert_as_fresh(shell: &mut EditorShell, picture: &RgbaImage, what: &str) {
    let fresh = Viewport::new().render(shell);
    assert_eq!(differing(&fresh, picture), 0, "{what}");
}

/// REQ-EDITOR-068, criteria 1, 2 and 6, and REQ-EDITOR-095, criteria 1 to 3: the project
/// has the render settings of a new project, with probes, ambient occlusion, contact
/// shadows, reflections, bloom and temporal smoothing.
#[test]
fn req_editor_068_the_picture_is_the_one_that_a_game_draws() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    session.camera.distance = 8.0;
    let mut shell = shell_with(session, demo::scene());
    let mut viewport = Viewport::new();
    let (config, note) = shell.session.viewport_render();
    assert_eq!(config, RenderChoices::for_new_project().config());
    assert_eq!(note, None);

    let (picture, pictures) = viewport.settle(&mut shell);
    assert!(pictures > 32, "the effects need {pictures} pictures");
    assert_same_picture(&picture, &picture_of_a_game(&shell.session, pictures));
    assert!(shell.session.take_notices().is_empty());
    // Settled: the interface asks for no more, and another picture is the same but for
    // the jitter of the smoothing.
    assert!(!viewport.draw(&mut shell));
    let next = viewport.render(&mut shell);
    assert_same_picture(&picture, &next);

    // With the model gone the picture is another one, so it was in the first.
    let document = shell.session.active_document_mut().expect("scene");
    document.entities.retain(|entity| entity.name != "Panel");
    assert!(differing(&picture, &viewport.render(&mut shell)) > 500);
}

#[test]
fn req_editor_068_an_entity_without_a_mesh_and_a_disabled_one_add_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let sun = DirectionalLight::default();
    let place = scene.spawn("Sun").component("DirectionalLight", &sun);
    place.build();
    scene.spawn_cube().material(matte(0.7, 0.3, 0.2)).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let before = viewport.render(&mut shell);

    let document = shell.session.active_document_mut().expect("scene");
    let camera = document.spawn_camera().position(1.0, 0.5, 1.0);
    camera.build();
    document
        .spawn_empty("Empty")
        .position(0.0, 1.5, 0.0)
        .build();
    let disabled = document.spawn_cube().position(1.5, 0.0, 0.0).build();
    let child = document.spawn_sphere().parent(disabled);
    child.position(0.0, 1.0, 0.0).build();
    document.get_entity_mut(disabled).expect("entity").enabled = false;
    let after = viewport.render(&mut shell);
    assert_eq!(differing(&before, &after), 0);
    assert_same_picture(&after, &picture_of_a_game(&shell.session, 1));
}

#[test]
fn req_editor_068_each_operation_is_in_the_next_picture() {
    type Operation = (&'static str, fn(&mut EditorSession));
    let operations: [Operation; 8] = [
        ("Create", |session| {
            assert!(session.create(NewEntity::Sphere));
        }),
        ("Inspector", |session| {
            let id = id_of(session, "Cube");
            let material = ComponentData::from_value(&matte(0.1, 0.8, 0.1)).expect("a material");
            assert!(session.set_component(id, "Material", material, None));
        }),
        ("gizmo", |session| {
            let id = id_of(session, "Cube");
            assert!(session.begin_transform_drag(id));
            assert!(session.drag_transform(vibe_core::Transform::from_xyz(1.5, 0.0, 0.0)));
            assert!(session.end_transform_drag());
        }),
        ("Hierarchy", |session| {
            let (cube, sphere) = (id_of(session, "Cube"), id_of(session, "Sphere"));
            assert_eq!(session.reparent(&[sphere], Some(cube)), 1);
        }),
        ("undo", |session| assert!(session.undo())),
        ("redo", |session| assert!(session.redo())),
        ("disable", |session| {
            let id = id_of(session, "Cube");
            assert!(session.set_entity_enabled(id, false));
        }),
        ("another tab", |session| {
            session.new_scene();
            assert!(session.create(NewEntity::Plane));
        }),
    ];
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Scene");
    let cube = scene.spawn_cube().position(1.0, 0.0, 0.0);
    cube.material(matte(0.7, 0.3, 0.2)).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let mut before = viewport.render(&mut shell);
    for (what, operation) in operations {
        operation(&mut shell.session);
        shell.session.clear_selection();
        let after = viewport.render(&mut shell);
        let changed = differing(&before, &after);
        assert!(changed > 200, "{what} changed {changed} pixels");
        assert_as_fresh(&mut shell, &after, what);
        before = after;
    }
}

fn id_of(session: &EditorSession, name: &str) -> uuid::Uuid {
    let document = session.active_document().expect("a scene is open");
    let mut entities = document.entities.iter();
    let found = entities.find(|entity| entity.name == name);
    found.unwrap_or_else(|| panic!("no entity {name}")).id
}

/// How many pixels of `a` have more light than those of `b`.
fn brighter_pixels(a: &RgbaImage, b: &RgbaImage) -> usize {
    let light = |pixel: &image::Rgba<u8>| pixel.0[..3].iter().map(|c| u32::from(*c)).sum::<u32>();
    let pixels = a.pixels().zip(b.pixels());
    pixels.filter(|(a, b)| light(a) > light(b) + 10).count()
}

#[test]
fn req_editor_068_a_scene_without_a_light_is_lit_and_stays_without_one() {
    let dir = TempDir::new().expect("temp dir");
    let mut shell = shell(&dir, SceneDocument::new("Dark"));
    let mut viewport = Viewport::new();
    let background = viewport.render(&mut shell);
    let document = shell.session.active_document_mut().expect("scene");
    document.spawn_cube().build();
    let lit = viewport.render(&mut shell);
    let brighter = brighter_pixels(&lit, &background);
    assert!(brighter > 500, "{brighter} pixels of the cube are brighter");
    let file = dir.path().join("dark.vscene");
    shell
        .session
        .save_active_scene_as(&file, std::time::Instant::now());
    let saved = SceneDocument::load(&file).expect("the saved scene");
    assert_eq!(saved.entities.len(), 1);
    let components: Vec<_> = saved.entities[0].components.keys().collect();
    assert_eq!(components, ["Material", "Mesh"]);
    let document = shell.session.active_document().expect("scene");
    assert_eq!(document.entities.len(), 1, "the Hierarchy has one entity");

    // A light of the scene that gives nothing puts the light of the editor out.
    let document = shell.session.active_document_mut().expect("scene");
    let black = DirectionalLight {
        intensity: 0.0,
        ..Default::default()
    };
    let light = document.spawn("Light");
    light.component("DirectionalLight", &black).build();
    let unlit = viewport.render(&mut shell);
    let brighter = brighter_pixels(&lit, &unlit);
    assert!(
        brighter > 500,
        "the light gave {brighter} pixels more light"
    );
    assert_same_picture(&unlit, &picture_of_a_game(&shell.session, 1));
}

#[test]
fn req_editor_068_a_model_that_cannot_be_read_is_named_in_the_console() {
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "demo", "Demo");
    let mut session = session(&dir);
    session.open_project(&root).expect("the project opens");
    // Settings that settle in one picture, so that each picture can be compared.
    assert!(session.set_render_choices(RenderChoices::default()));
    session.show_grid = false;
    let mut scene = SceneDocument::new("Scene");
    scene.spawn_cube().material(matte(0.7, 0.3, 0.2)).build();
    let mut shell = shell_with(session, scene);
    let mut viewport = Viewport::new();
    let before = viewport.render(&mut shell);
    shell.session.take_notices();

    let document = shell.session.active_document_mut().expect("scene");
    let robot = document.spawn("Robot").position(1.0, 0.0, 0.0);
    robot.mesh_asset("models/robot.glb").build();
    assert!(viewport.draw(&mut shell), "the interface has a message");
    let after = viewport.render(&mut shell);
    assert_eq!(differing(&before, &after), 0, "the rest is drawn as before");
    let notices = shell.session.take_notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].level, NoticeLevel::Error);
    assert!(notices[0].message.contains("models/robot.glb"));

    // The message is not repeated.
    viewport.draw(&mut shell);
    shell.session.camera.orbit(20.0, 0.0, 0.01);
    assert!(!viewport.draw(&mut shell));
    assert!(shell.session.take_notices().is_empty());
}

#[test]
fn req_editor_068_a_scene_that_a_game_refuses_is_shown_with_a_message() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Broken");
    let cube = scene.spawn_cube().position(1.0, 0.0, 0.0).build();
    let mut shell = shell(&dir, scene);
    let mut viewport = Viewport::new();
    let whole = viewport.render(&mut shell);

    // A parent that is not in the scene: the cube is drawn at its own transform.
    let document = shell.session.active_document_mut().expect("scene");
    document.get_entity_mut(cube).expect("cube").parent = Some(uuid::Uuid::new_v4());
    assert_eq!(differing(&whole, &viewport.render(&mut shell)), 0);
    let notices = shell.session.take_notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].message.contains("not in the scene"));

    // An instance of a scene that is not there, beside it.
    let document = shell.session.active_document_mut().expect("scene");
    document.get_entity_mut(cube).expect("cube").parent = None;
    document.add_entity(EntityData::new("House").with_instance("house.vscene"));
    assert_eq!(differing(&whole, &viewport.render(&mut shell)), 0);
    assert_eq!(shell.session.take_notices().len(), 1);
}

/// A turn that `looking_at` of the scene builder gives is that of the editor's camera, so the
/// pictures of a game in this file look where the editor looks.
#[test]
fn the_camera_of_the_game_looks_where_the_editor_looks() {
    let mut scene = SceneDocument::new("Scene");
    let camera = vibe_editor_camera();
    let id = scene.spawn("Camera").position_vec(camera.0);
    let id = id.looking_at(camera.1).build();
    let rotation: Quat = scene.get_entity(id).expect("camera").transform.rotation;
    let towards = (camera.1 - camera.0).normalize();
    assert!((rotation * Vec3::NEG_Z).distance(towards) < 1e-5);
    assert!((rotation * Vec3::X).y.abs() < 1e-5, "the horizon is level");
}

fn vibe_editor_camera() -> (Vec3, Vec3) {
    let dir = TempDir::new().expect("temp dir");
    let camera = session(&dir).camera.clone();
    (camera.position(), camera.target)
}

/// TEMPORARY (#760): measures the frames of the demo scene; fails to show the numbers on CI.
#[test]
fn measure_760_frame_costs() {
    use std::fmt::Write as _;
    use std::time::Instant;
    let dir = TempDir::new().expect("temp dir");
    let mut session = demo::session(&dir);
    session.show_grid = false;
    session.camera.distance = 8.0;
    let shell = shell_with(session, demo::scene());
    let mut out = String::new();
    let session = &shell.session;
    let mut scene = session.active_document().expect("a scene").clone();
    let folder = session.asset_folder();
    for entity in &mut scene.entities {
        entity.components.remove("Camera");
        let Some(data) = entity.components.get_mut("Mesh") else {
            continue;
        };
        let mesh: Mesh = data.to_value().expect("a mesh");
        if let MeshSource::Asset(path) = mesh.source {
            let path = folder.join(path).to_string_lossy().into_owned();
            *data = ComponentData::from_value(&Mesh::asset(path)).expect("a mesh");
        }
    }
    let view = &session.camera;
    let place = scene.spawn("Editor").position_vec(view.position());
    place
        .rotation(view.rotation())
        .camera(Camera::default())
        .build();
    crate::support::gpu_driver::keep_driver_loaded();
    let (config, _) = session.viewport_render();
    let variants: Vec<(&str, vibe_engine::renderer::RenderConfig)> = vec![
        ("new project", config.clone()),
        (
            "no probes",
            vibe_engine::renderer::RenderConfig {
                indirect_light: vibe_engine::renderer::IndirectLight::SkyOnly,
                ..config.clone()
            },
        ),
        ("default", vibe_engine::renderer::RenderConfig::default()),
    ];
    for (name, config) in variants {
        let start = Instant::now();
        let mut game = HeadlessRenderer::new(scene.clone(), config, SIZE[0], SIZE[1]).expect("r");
        let made = start.elapsed();
        let start = Instant::now();
        game.run(1).expect("f");
        let first = start.elapsed();
        let start = Instant::now();
        game.run(5).expect("f");
        let frame = start.elapsed() / 5;
        let passes = game.measure_passes().expect("p");
        let _ = writeln!(
            out,
            "== {name}: made {made:?}, first {first:?}, then {frame:?}/frame"
        );
        for pass in &passes {
            let _ = writeln!(out, "   {:<28} {:>10.2?}", pass.name, pass.total);
        }
    }
    let mut viewport = Viewport::new();
    let mut shell = shell;
    let start = Instant::now();
    for _ in 0..5 {
        viewport.draw(&mut shell);
    }
    let _ = writeln!(out, "== viewport picture: {:?}", start.elapsed() / 5);
    panic!("MEASURE760\n{out}");
}
