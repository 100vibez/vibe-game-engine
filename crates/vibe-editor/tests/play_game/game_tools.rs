//! The editor's tools over the picture of the game in the Viewport (REQ-EDITOR-273,
//! ADR-0130): the game watches the selection and says where it draws it with each frame, the
//! gizmo is there and a drag sends edits from there, and a click selects what the game draws
//! under the pointer.
//!
//! The game is `viewport::program_for_the_viewport`, which draws every entity
//! [`GAME_SHIFT`] from where the scene has it, as physics would have moved it, and sees
//! through a camera at [`GAME_CAMERA`].

pub(super) mod surface;
use std::time::Instant;

use egui_kittest::kittest::Queryable;
use glam::Vec3;
use tempfile::TempDir;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_editor::session::{EditorSession, GizmoMode, NewEntity};
use vibe_editor::shell::EditorShell;
use vibe_renderer::Ray;

use super::live_edits::{edits, wait_for_edits, GAME};
use super::viewport::{play_in_viewport, GAME_CAMERA, GAME_SHIFT};
use super::{session_playing_with, PATIENCE};
use crate::support::{harness_of, Shell};

/// A session that plays the game in the Viewport, with a cube at `at` in the scene; the id
/// of the cube.
fn playing_with_cube(dir: &TempDir, at: Vec3) -> (EditorSession, Uuid) {
    let mut session = session_playing_with(dir, Some(GAME));
    assert!(session.create(NewEntity::Cube));
    let document = session.active_document_mut().expect("a scene");
    let cube = document.entities.last_mut().expect("the cube");
    cube.transform.position = at;
    let id = cube.id;
    session.set_selection(Vec::new());
    (play_in_viewport(session), id)
}

/// Takes the messages of the game and shows its frames, without a GPU, until `done`. A frame
/// shown so is not read: the editor holds it (`Shown`), and the game draws the next.
fn show_frames_until(session: &mut EditorSession, done: impl Fn(&EditorSession) -> bool) {
    let start = Instant::now();
    while !done(session) {
        assert!(start.elapsed() < PATIENCE, "waited too long");
        session.update_game();
        session.show_game_frame(|_, _| Ok(()));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Where the game draws `id`, once it says so.
fn game_position(session: &mut EditorSession, id: Uuid) -> Vec3 {
    show_frames_until(session, |s| s.game_place(id).is_some());
    let placed = session.game_place(id).expect("the place of the game");
    placed.place.w_axis.truncate()
}

#[test]
fn req_editor_273_the_game_says_the_camera_and_where_it_draws_the_selection() {
    let dir = TempDir::new().expect("temp dir");
    let at = Vec3::new(0.0, 1.0, 0.0);
    let (mut session, cube) = playing_with_cube(&dir, at);
    show_frames_until(&mut session, |s| s.game_camera().is_some());
    let (camera, size) = session.game_camera().expect("the camera of the frame");
    assert_eq!(size, [64, 32], "the size of the frame");
    assert_eq!(camera.position(), GAME_CAMERA);
    assert!(session.game_place(cube).is_none(), "nothing is selected");

    session.set_selection(vec![cube]);
    assert_eq!(game_position(&mut session, cube), at + GAME_SHIFT);
    session.set_selection(Vec::new());
    show_frames_until(&mut session, |s| s.game_place(cube).is_none());
    session.stop();
}

#[test]
fn req_editor_273_a_drag_starts_where_the_game_draws_and_sends_edits() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, cube) = playing_with_cube(&dir, Vec3::ZERO);
    session.set_selection(vec![cube]);
    let drawn = game_position(&mut session, cube);
    let before = edits(&session).len();

    assert!(session.begin_transform_drag(cube));
    let lifted = drawn + Vec3::Y;
    let moved = Transform::from_position(lifted);
    assert!(session.drag_transform(moved));
    assert!(session.end_transform_drag());

    let document = session.active_document().expect("a scene");
    let transform = document.get_entity(cube).expect("the cube").transform;
    assert_eq!(
        transform.position, lifted,
        "the scene has it where it was put"
    );
    let got = wait_for_edits(&mut session, before + 1);
    let edit = got.last().expect("the edit of the drag");
    assert_eq!(edit.changed.len(), 1, "{edit:?}");
    assert_eq!(edit.changed[0].id, cube);
    assert_eq!(edit.changed[0].position, Some(lifted), "set, not moved by");
    session.stop();
}

#[test]
fn req_editor_273_a_click_selects_what_the_game_draws_there() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, cube) = playing_with_cube(&dir, Vec3::ZERO);
    let towards = |point: Vec3| Ray::new(GAME_CAMERA, point - GAME_CAMERA);

    // Where the scene has the cube, the game draws nothing.
    session.pick_in_game(towards(Vec3::ZERO), false);
    show_frames_until(&mut session, |s| !s.game_pick_waits());
    assert!(session.selection().is_empty());

    session.pick_in_game(towards(GAME_SHIFT), false);
    assert!(session.game_pick_waits(), "until the game answers");
    show_frames_until(&mut session, |s| !s.game_pick_waits());
    assert_eq!(session.selection(), [cube]);

    // Ctrl takes it out again; a click on nothing clears the selection.
    session.pick_in_game(towards(GAME_SHIFT), true);
    show_frames_until(&mut session, |s| !s.game_pick_waits());
    assert!(session.selection().is_empty());
    session.set_selection(vec![cube]);
    session.pick_in_game(towards(Vec3::new(0.0, 4.0, 0.0)), false);
    show_frames_until(&mut session, |s| !s.game_pick_waits());
    assert!(session.selection().is_empty());
    session.stop();
}

/// Runs the shell, showing the game's frames without a GPU, until `done`.
fn run_until(harness: &mut Shell, done: impl Fn(&EditorShell) -> bool) {
    let start = Instant::now();
    while !done(harness.state()) {
        assert!(start.elapsed() < PATIENCE, "waited too long");
        harness.state_mut().session.show_game_frame(|_, _| Ok(()));
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run();
}

/// Where a point of the world is in the Viewport, seen by the camera of the game.
fn on_screen(shell: &EditorShell, point: Vec3) -> egui::Pos2 {
    let rect = shell.viewport.rect;
    let (camera, [width, height]) = shell.session.game_camera().expect("the camera");
    let pixels = camera.point_of(point).expect("in front of the camera");
    let scale = egui::vec2(width as f32 / rect.width(), height as f32 / rect.height());
    rect.min + egui::vec2(pixels.x, pixels.y) / scale
}

/// A click of the primary button at `at`.
fn click(harness: &mut Shell, at: egui::Pos2) {
    drag(harness, at, at);
}

/// Presses the primary button at `from`, moves to `to` in steps, and lets go.
fn drag(harness: &mut Shell, from: egui::Pos2, to: egui::Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness.hover_at(from);
    harness.run();
    harness.event(button(from, true));
    harness.run();
    if from != to {
        for step in 1..=5 {
            harness.hover_at(from + (to - from) * (step as f32 / 5.0));
            harness.run();
        }
    }
    harness.event(button(to, false));
    harness.run();
}

/// Where the scene has `id` now, once the game got an edit with that position.
fn moved_and_sent(session: &mut EditorSession, id: Uuid) -> Vec3 {
    let document = session.active_document().expect("a scene");
    let position = document
        .get_entity(id)
        .expect("the entity")
        .transform
        .position;
    let start = Instant::now();
    loop {
        session.update_game();
        let got = edits(session);
        let last = got.iter().rev().find_map(|edit| edit.changed.first());
        if last.and_then(|change| change.position) == Some(position) {
            return position;
        }
        assert!(
            start.elapsed() < PATIENCE,
            "the game got no edit of {position}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn req_editor_273_the_viewport_picks_and_drags_the_gizmo_over_the_game() {
    let dir = TempDir::new().expect("temp dir");
    let (session, cube) = playing_with_cube(&dir, Vec3::ZERO);
    let mut harness = harness_of(EditorShell::new(session));
    run_until(&mut harness, |shell| shell.session.game_camera().is_some());
    // The game has the input: a click is the game's.
    let drawn = on_screen(harness.state(), GAME_SHIFT);
    harness.hover_at(drawn);
    harness.run();
    assert!(harness.query_by_label("Move tool").is_none(), "no tools");

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F1);
    harness.run();
    assert!(harness.query_by_label("Move tool").is_some(), "the tools");
    harness.get_by_label("Move tool").click();
    harness.run();
    assert_eq!(harness.state().session.gizmo_mode, GizmoMode::Translate);

    // A click on the cube where the game draws it selects it.
    click(&mut harness, drawn);
    run_until(&mut harness, |shell| shell.session.selection() == [cube]);
    run_until(&mut harness, |shell| {
        shell.session.game_place(cube).is_some()
    });

    // The arrow of X, from the middle of its line, 40 points to the right.
    let size = (GAME_CAMERA - GAME_SHIFT).length() * 0.15;
    let on_arrow = on_screen(harness.state(), GAME_SHIFT + Vec3::X * size * 0.4);
    drag(&mut harness, on_arrow, on_arrow + egui::vec2(40.0, 0.0));
    let session = &mut harness.state_mut().session;
    let position = moved_and_sent(session, cube);
    assert!(
        position.x > GAME_SHIFT.x + 0.1,
        "moved along X from the game's place: {position}"
    );
    assert_eq!((position.y, position.z), (0.0, 0.0), "{position}");

    // The pill gives the input to the game.
    harness
        .get_by_label_contains("or a click here gives it to the game")
        .click();
    harness.run();
    assert!(harness.state().session.game_has_input());
    assert!(harness.query_by_label("Move tool").is_none());
    harness.state_mut().session.stop();
}

#[test]
fn req_editor_278_tools_pick_and_drag_on_stretched_and_resized_frames() {
    for (width, shown) in [(960., false), (1380., false), (960., true), (1380., true)] {
        let dir = TempDir::new().expect("project");
        let (mut session, cube) = playing_with_cube(&dir, Vec3::ZERO);
        session.set_selection(vec![cube]);
        session.set_game_input(false);
        session.gizmo_mode = GizmoMode::Translate;
        let mut h = harness_of(EditorShell::new(session));
        h.set_pixels_per_point(1.5);
        h.run();
        run_until(&mut h, |s| {
            s.session.game_place(cube).is_some()
                && s.session.game_camera().expect("camera").1 == s.viewport.size_px
        });
        let old = h.state().viewport.size_px;
        h.set_size(egui::vec2(width, 630.));
        h.run();
        assert_ne!(old, h.state().viewport.size_px);
        if shown {
            run_until(&mut h, |s| {
                s.session.game_camera().expect("camera").1 == s.viewport.size_px
            });
        }
        let drawn = on_screen(h.state(), GAME_SHIFT);
        check_strip(&mut h, cube, drawn);
        let size = (GAME_CAMERA - GAME_SHIFT).length() * 0.15;
        let handle = on_screen(h.state(), GAME_SHIFT + Vec3::X * size * 0.4);
        let button = h.get_by_label_contains("Give the input").rect();
        drag(
            &mut h,
            handle,
            egui::pos2(handle.x + 30., button.center().y),
        );
        assert!(!h.state().session.is_dragging_transform());
        assert!(!h.state().session.game_has_input());
        let position = moved_and_sent(&mut h.state_mut().session, cube);
        assert!(position.x > GAME_SHIFT.x);
        assert_eq!((position.y, position.z), (0., 0.));
        h.state_mut().session.set_selection(Vec::new());
        click(&mut h, drawn);
        super::step_until(&mut h, |s| !s.session.game_pick_waits());
        assert_eq!(h.state().session.selection(), [cube]);
        assert_eq!(
            h.state().session.game_camera().expect("camera").1 == old,
            !shown
        );
        h.state_mut().session.stop();
    }
}

fn check_strip(h: &mut Shell, cube: Uuid, drawn: egui::Pos2) {
    let button = h.get_by_label_contains("Give the input").rect();
    let strip = button.center();
    assert!(h.get_by_label("Move tool").rect().top() >= button.bottom());
    h.hover_at(strip);
    for key in [egui::Key::Q, egui::Key::W, egui::Key::E, egui::Key::R] {
        h.key_press(key);
        h.run();
        assert_eq!(h.state().session.gizmo_mode, GizmoMode::Translate);
    }
    h.event(egui::Event::Zoom(1.2));
    h.run();
    drag(h, strip, drawn);
    assert!(!h.state().session.game_pick_waits());
    assert_eq!(h.state().session.selection(), [cube]);
    assert!(!h.state().session.is_dragging_transform());
    assert!(!h.state().session.game_has_input());
    assert!(h
        .output()
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, egui::Shape::Path(path)
        if path.closed && path.points.len() >= 4
        && egui::Rect::from_points(&path.points).contains(drawn)
        && s.clip_rect.top() >= button.bottom())));
}

mod camera;
