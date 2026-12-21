//! The 2D mode of the viewport (REQ-EDITOR-148): the menu item that switches it, the camera
//! that moves and zooms in the plane, and the scenes that keep their mode. The sprites and
//! the gizmo are in `two_d_sprites`. Nothing here draws the scene.

use vibe_editor::session::{VIEW_2D, VIEW_KEY};
use vibe_editor::viewport::OrbitCamera;
use vibe_renderer::{Camera, PictureRect, Projection, Sprite};
use vibe_scene::SceneDocument;

use super::*;

/// A sprite of 2 by 1 units around its entity, without a picture: a part of 4 by 2 pixels,
/// 2 pixels to a unit.
pub(super) fn card() -> Sprite {
    Sprite::default()
        .with_rect(PictureRect::new(0, 0, 4, 2))
        .with_pixels_per_unit(2.0)
}

/// A shell with a scene of `sprites`, each a name, a transform and a sprite, in the 2D mode.
pub(super) fn shell_2d(dir: &TempDir, sprites: &[(&str, Transform, Sprite)]) -> Shell {
    let mut session = session(dir, &[]);
    let document = session.active_document_mut().expect("a scene is open");
    for (name, transform, sprite) in sprites {
        let mut entity = document.spawn_empty(*name).into_entity();
        entity.transform = *transform;
        let data = vibe_scene::ComponentData::from_value(sprite).expect("a sprite");
        entity.components.insert("Sprite".to_string(), data);
        document.add_entity(entity);
    }
    assert!(session.set_2d(true));
    session.gizmo_mode = GizmoMode::Select;
    harness(session)
}

fn camera(harness: &Shell) -> OrbitCamera {
    harness.state().session.camera.clone()
}

/// Drags with `button` from `from` to `to` with `modifiers` held, in steps.
fn drag_with(
    harness: &mut Shell,
    button: egui::PointerButton,
    (from, to): (egui::Pos2, egui::Pos2),
    modifiers: egui::Modifiers,
) {
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.hover_at(from);
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    };
    harness.event(press(from, true));
    harness.run();
    for step in [0.25, 0.5, 0.75, 1.0] {
        harness.hover_at(from.lerp(to, step));
        harness.run();
    }
    harness.event(press(to, false));
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

/// One line of the wheel at `pos`.
fn wheel_at(harness: &mut Shell, pos: egui::Pos2, lines: f32) {
    harness.hover_at(pos);
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, lines),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..10 {
        harness.step();
    }
}

fn looks_along_minus_z(camera: &OrbitCamera) -> bool {
    camera.forward().abs_diff_eq(Vec3::NEG_Z, 1e-5) && camera.right().abs_diff_eq(Vec3::X, 1e-5)
}

/// Chooses `item` in the menu of the projection.
pub(super) fn choose(harness: &mut Shell, item: &str) {
    click_button(harness, "Projection");
    click_button(harness, item);
}

/// Criteria 1 and 3: the menu of the projection switches without changing the scene, and the
/// camera of the 3D mode comes back as it was.
#[test]
fn req_editor_148_the_projection_menu_switches_and_keeps_the_3d_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    harness.state_mut().session.camera.orbit(25.0, 15.0, 0.01);
    harness.run();
    let three_d = camera(&harness);

    let scene = harness.state_mut().session.scenes.active_scene_mut();
    scene.expect("a scene").mark_clean();
    choose(&mut harness, "2D");
    let session = &harness.state().session;
    assert!(session.is_2d());
    let scene = session.scenes.active_scene().expect("a scene");
    assert!(
        !scene.is_dirty(),
        "a view is no change of the scene (ADR-0110)"
    );
    assert!(scene.document().metadata.is_empty());
    assert!(looks_along_minus_z(&session.camera) && session.camera.orthographic);
    for gone in ["Camera speed", "Switch perspective and orthographic"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone} in 2D");
    }

    let centre = harness.state().viewport.rect.center();
    let to = centre + egui::vec2(60.0, 0.0);
    drag_with(
        &mut harness,
        egui::PointerButton::Middle,
        (centre, to),
        egui::Modifiers::NONE,
    );
    let two_d = camera(&harness);
    choose(&mut harness, "Perspective");
    let back = camera(&harness);
    assert!(!harness.state().session.is_2d());
    assert_eq!(
        (back.target, back.rotation(), back.distance),
        (three_d.target, three_d.rotation(), three_d.distance)
    );
    assert!(harness.query_by_label("Camera speed").is_some());
    choose(&mut harness, "2D");
    assert_eq!(
        camera(&harness).target,
        two_d.target,
        "the 2D camera stays too"
    );
    // A view along an axis is a view of the 3D mode.
    choose(&mut harness, "Top");
    assert!(!harness.state().session.is_2d());
    assert_eq!(
        camera(&harness).axis_view(),
        Some(vibe_editor::viewport::AxisView::Top)
    );
}

/// Criterion 2: the camera pans in the plane and never turns.
#[test]
fn req_editor_148_drags_pan_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    let point = Vec3::new(1.0, 1.0, 0.0);
    let moves = [
        (egui::PointerButton::Middle, egui::Modifiers::NONE),
        (egui::PointerButton::Secondary, egui::Modifiers::NONE),
        (egui::PointerButton::Primary, egui::Modifiers::ALT),
    ];
    for (button, modifiers) in moves {
        let from = screen(&harness, point);
        let to = from + egui::vec2(-50.0, 30.0);
        drag_with(&mut harness, button, (from, to), modifiers);
        let after = screen(&harness, point);
        assert!(
            after.distance(to) < 1.0,
            "{button:?}: {after:?} is not {to:?}"
        );
        assert!(
            looks_along_minus_z(&camera(&harness)),
            "{button:?} turned it"
        );
    }
}

/// Criterion 2: the wheel zooms around the pointer, and so do Alt and the right button; Home
/// puts the camera back.
#[test]
fn req_editor_148_the_wheel_zooms_around_the_pointer() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    let pointer = screen(&harness, Vec3::new(1.0, 1.0, 0.0)) + egui::vec2(40.0, -20.0);
    let height = camera(&harness).orthographic_height();
    let under = |harness: &Shell| {
        let rect = harness.state().viewport.rect;
        let view = camera(harness).view(glam::Vec2::new(rect.width(), rect.height()));
        let local = pointer - rect.min;
        view.ray((local.x, local.y)).origin.truncate()
    };
    let before = under(&harness);
    wheel_at(&mut harness, pointer, 2.0);
    assert!(camera(&harness).orthographic_height() < height, "zoomed in");
    assert!(
        under(&harness).distance(before) < 1e-3,
        "the point stays under the pointer"
    );
    assert!(looks_along_minus_z(&camera(&harness)));
    // Alt and the right button zoom: down zooms in.
    let zoomed = camera(&harness).orthographic_height();
    let down = (pointer, pointer + egui::vec2(0.0, 40.0));
    drag_with(
        &mut harness,
        egui::PointerButton::Secondary,
        down,
        egui::Modifiers::ALT,
    );
    assert!(camera(&harness).orthographic_height() < zoomed, "zoomed in");
    assert!(looks_along_minus_z(&camera(&harness)));

    // Home puts the camera of the 2D mode back where it starts.
    harness.hover_at(harness.state().viewport.rect.center());
    harness.key_press(egui::Key::Home);
    harness.run();
    let start = OrbitCamera::two_d_start();
    assert_eq!(
        (camera(&harness).target, camera(&harness).distance),
        (start.target, start.distance)
    );
}

/// Criteria 3 and 6: a scene whose file names the 2D mode opens in it, over the place of its
/// camera; each tab has its own mode, and a new scene is 3D.
#[test]
fn req_editor_148_a_scene_opens_in_its_mode_and_each_tab_has_its_own() {
    let dir = TempDir::new().expect("temp dir");
    let mut scene = SceneDocument::new("Level");
    let lens = Camera {
        projection: Projection::Orthographic {
            height: 12.0,
            near: 0.1,
            far: 100.0,
        },
        is_active: true,
    };
    scene
        .spawn("Camera")
        .position_vec(Vec3::new(4.0, 3.0, 10.0))
        .camera(lens)
        .build();
    scene.metadata.insert(VIEW_KEY.to_string(), VIEW_2D.into());
    let file = dir.path().join("level.vscene");
    std::fs::write(&file, serde_json::to_string(&scene).expect("text")).expect("a file");

    let mut harness = harness(session(&dir, &[]));
    let three_d = camera(&harness);
    harness.state_mut().session.open_scene(&file);
    harness.run();
    let opened = camera(&harness);
    assert!(harness.state().session.is_2d() && opened.two_d);
    assert_eq!(opened.target.truncate(), glam::Vec2::new(4.0, 3.0));
    assert!((opened.orthographic_height() - 12.0).abs() < 1e-3);

    // The first tab is 3D, with its camera as it was.
    let first = harness
        .state()
        .session
        .scenes
        .iter()
        .next()
        .expect("a tab")
        .tab_id();
    harness.state_mut().session.activate_scene(first);
    harness.run();
    assert!(!camera(&harness).two_d);
    assert_eq!(camera(&harness).target, three_d.target);

    harness.state_mut().session.new_scene();
    harness.run();
    assert!(!harness.state().session.is_2d() && !camera(&harness).two_d);
}

/// Criterion 7: during Play the mode cannot change.
#[test]
fn req_editor_148_the_mode_does_not_change_during_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    assert!(harness.state_mut().session.play());
    harness.run();
    click_button(&mut harness, "Projection");
    assert!(is_disabled(&harness, "2D") && is_disabled(&harness, "Perspective"));
    assert!(!harness.state_mut().session.set_2d(false));
    assert!(harness.state().session.is_2d());
}

/// Criterion 2: Focus centres the selection in the plane and keeps the camera on it.
#[test]
fn req_editor_148_focus_shows_the_rectangle_of_a_sprite_in_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let big = Sprite::default()
        .with_rect(PictureRect::new(0, 0, 8, 4))
        .with_pixels_per_unit(1.0);
    let at = Transform::from_xyz(10.0, 5.0, 3.0);
    let mut harness = shell_2d(&dir, &[("Big", at, big)]);
    let big = id(&harness, "Big");
    harness.state_mut().session.set_selection(vec![big]);
    harness.hover_at(harness.state().viewport.rect.center());
    harness.key_press(egui::Key::F);
    harness.run();
    let camera = camera(&harness);
    assert_eq!(camera.target, Vec3::new(10.0, 5.0, 0.0));
    assert!(looks_along_minus_z(&camera));
    let rect = harness.state().viewport.rect;
    let height = camera.orthographic_height();
    let width = height * rect.width() / rect.height();
    assert!(
        height > 4.0 && width > 8.0,
        "{width} by {height} shows 8 by 4"
    );
}

/// Criterion 2: a model dropped from the Assets pane lands on the plane Z = 0 under the
/// pointer, also with the camera far from it.
#[test]
fn req_editor_148_a_dropped_model_lands_on_the_plane() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = super::drop::project_session(&dir);
    assert!(session.set_2d(true));
    session.camera.distance = 150.0;
    let mut harness = harness(session);
    let target = Vec3::new(30.0, -20.0, 0.0);
    let from = super::drop::tile_centre(&harness, "robot.glb");
    let to = screen(&harness, target);
    drag(&mut harness, from, to);
    assert_near(transform(&harness, "robot").position, target, 0.3);
}

/// Criterion 1: in a narrow pane the View menu switches too, and has no camera speed in 2D.
#[test]
fn req_editor_148_the_view_menu_of_a_narrow_pane_switches() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir, &[]));
    harness.set_size(egui::vec2(900.0, 700.0));
    harness.run();
    click_button(&mut harness, "View");
    assert!(harness.query_by_label("Camera speed").is_some());
    harness.get_by_label("2D").click();
    harness.run();
    assert!(harness.state().session.is_2d());
    assert!(
        harness.query_by_label("Camera speed").is_none(),
        "no speed in 2D"
    );
}

/// Criterion 1: the item 2D is shown as chosen in the 2D mode.
#[test]
fn req_editor_148_the_menu_shows_the_2d_mode_as_chosen() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_2d(&dir, &[]);
    click_button(&mut harness, "Projection");
    assert!(is_shown_selected(&harness, "2D"));
    assert!(!is_shown_selected(&harness, "Perspective"));
}

/// A project with the scene `Content/Scenes/Level.vscene`, whose file names `mode`, if any.
fn project_with_level(dir: &TempDir, mode: Option<&str>) -> (EditorSession, std::path::PathBuf) {
    let root = dir.path().join("game");
    vibe_editor::project::ProjectState::create(&root, "Game").expect("a project");
    let mut scene = SceneDocument::new("Level");
    if let Some(mode) = mode {
        scene.metadata.insert(VIEW_KEY.to_string(), mode.into());
    }
    let file = root.join("Content/Scenes/Level.vscene");
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("folders");
    std::fs::write(&file, serde_json::to_string(&scene).expect("text")).expect("a file");
    let mut session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    session.open_project(&root).expect("the project opens");
    (session, file)
}

/// Criterion 6: the mode chosen for a scene of a project is kept for the next time it opens,
/// also after the editor closed, and the file is not changed.
#[test]
fn req_editor_148_the_mode_is_kept_for_the_next_opening() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = project_with_level(&dir, None);
    let before = std::fs::read_to_string(&file).expect("the file");
    assert!(session.open_scene(&file));
    assert!(!session.is_2d());
    assert!(session.set_2d(true));
    let tab = session.scenes.active_scene().expect("the scene").tab_id();
    assert!(session.close_scene(tab));
    assert!(session.open_scene(&file));
    assert!(session.is_2d(), "opened again in 2D");
    assert_eq!(std::fs::read_to_string(&file).expect("the file"), before);

    let mut later = EditorSession::with_preferences_path(dir.path().join("later.json"));
    later
        .open_project(&dir.path().join("game"))
        .expect("the project opens");
    assert!(later.open_scene(&file));
    assert!(later.is_2d(), "kept for the next run of the editor");
}

/// Criterion 6: a mode chosen by the user wins over the mode that the file names.
#[test]
fn req_editor_148_a_kept_mode_wins_over_the_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = project_with_level(&dir, Some(VIEW_2D));
    assert!(session.open_scene(&file));
    assert!(session.is_2d(), "the file names 2D");
    assert!(session.set_2d(false));
    let tab = session.scenes.active_scene().expect("the scene").tab_id();
    assert!(session.close_scene(tab));
    assert!(session.open_scene(&file));
    assert!(!session.is_2d(), "the user chose 3D");
}
