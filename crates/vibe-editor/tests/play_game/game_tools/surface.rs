//! REQ-EDITOR-279 c9: release and answer can be many frames apart.
use super::super::root_of;
use super::*;
use std::{fs, path::Path, time::Duration};

pub(crate) fn hold_places() {
    let now = Instant::now();
    if Path::new("hold").exists() {
        fs::write("asked", []).expect("request arrived");
        while Path::new("hold").exists() && now.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn started(dir: &TempDir) -> Shell {
    let (mut session, id) = playing_with_cube(dir, Vec3::ZERO);
    let root = root_of(&session);
    fs::create_dir_all(root.join("Content")).expect("content");
    fs::write(root.join("Content/robot.glb"), []).expect("tile");
    fs::write(root.join("hold"), []).expect("hold");
    session.set_locked(id, true);
    session.set_game_input(false);
    let mut h = harness_of(EditorShell::new(session));
    h.set_size(egui::vec2(1280., 1000.));
    run_until(&mut h, |shell| shell.session.game_camera().is_some());
    h
}

fn release(h: &mut Shell, to: egui::Pos2) {
    let from = h
        .query_all_by_label("robot.glb")
        .map(|n| n.rect())
        .find(|r| r.height() > 60.)
        .expect("model tile")
        .center();
    // Pressing a tile gives input to the editor. Transfer it back just
    // before release when exercising refusal with game input.
    let game = h.state().session.game_has_input();
    h.hover_at(from);
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    if game {
        h.state_mut().session.set_game_input(true);
    }
    h.drop_at(to);
    h.run();
}

fn robot(s: &EditorSession) -> Option<Vec3> {
    s.active_document()?
        .entities
        .iter()
        .find(|e| e.name == "robot")
        .map(|e| e.transform.position)
}

#[test]
fn req_editor_279_only_last_drop_lands_on_the_game_surface_even_after_focus_changes() {
    let dir = TempDir::new().expect("project");
    let mut h = started(&dir);
    let root = root_of(&h.state().session);
    let empty = on_screen(h.state(), Vec3::ZERO);
    release(&mut h, empty);
    run_until(&mut h, |_| root.join("asked").exists());
    let point = GAME_SHIFT + Vec3::Z * 0.5;
    let to = on_screen(h.state(), point);
    release(&mut h, to);
    assert!(robot(&h.state().session).is_none());
    h.state_mut().session.set_game_input(true);
    fs::remove_file(root.join("hold")).expect("answer");
    run_until(&mut h, |shell| robot(&shell.session).is_some());
    let s = &mut h.state_mut().session;
    let at = robot(s).expect("added");
    assert!(at.distance(point) < 0.001, "{at}");
    assert!(s.undo());
    assert!(robot(s).is_none());
    s.stop();
}

#[test]
fn req_editor_279_stop_switch_and_expiry_discard_pending_answers() {
    for reason in [
        "Play stopped",
        "active scene changed",
        "scene restarted",
        "within 2 seconds",
    ] {
        let dir = TempDir::new().expect("project");
        let mut h = started(&dir);
        let root = root_of(&h.state().session);
        let to = on_screen(h.state(), GAME_SHIFT);
        release(&mut h, to);
        run_until(&mut h, |_| root.join("asked").exists());
        let s = &mut h.state_mut().session;
        match reason {
            "Play stopped" => {
                s.stop();
            }
            "scene restarted" => assert!(s.restart_scene()),
            "active scene changed" => {
                s.scenes.new_scene();
            }
            _ => std::thread::sleep(Duration::from_millis(2010)),
        }
        s.update_game();
        let notices = s.take_notices();
        assert!(
            notices.iter().any(|n| n.message.contains(reason)),
            "{notices:?}"
        );
        fs::remove_file(root.join("hold")).expect("answer");
        if s.game_in_viewport() {
            s.pick_in_game(Ray::new(GAME_CAMERA, -GAME_CAMERA), false);
            show_frames_until(s, |s| !s.game_pick_waits());
            s.stop();
        }
        assert!(robot(s).is_none());
    }
}

#[test]
fn req_editor_279_game_input_and_absent_camera_refuse_before_a_request() {
    let dir = TempDir::new().expect("project");
    let mut h = started(&dir);
    let root = root_of(&h.state().session);
    let to = on_screen(h.state(), GAME_SHIFT);
    h.state_mut().session.set_game_input(true);
    release(&mut h, to);
    h.state_mut().session.set_game_input(false);
    fs::write(root.join("no-camera"), []).expect("disable camera");
    run_until(&mut h, |shell| shell.session.game_camera().is_none());
    release(&mut h, to);
    fs::remove_file(root.join("no-camera")).expect("enable camera");
    run_until(&mut h, |shell| shell.session.game_camera().is_some());
    h.get_by_label("Console").click();
    h.run();
    for reason in ["the game has input", "no game camera"] {
        h.get_by_label(&format!("[WARN] Cannot drop a model: {reason}"));
    }
    h.get_by_label("Assets").click();
    h.run();
    assert!(!root.join("asked").exists());
    assert!(robot(&h.state().session).is_none());
    fs::remove_file(root.join("hold")).expect("allow answer");
    let target = Vec3::NEG_X;
    let to = on_screen(h.state(), target);
    release(&mut h, to);
    run_until(&mut h, |shell| robot(&shell.session).is_some());
    assert!(
        robot(&h.state().session)
            .expect("on ground")
            .distance(target)
            < 0.001
    );
    h.state_mut().session.stop();
}

#[test]
fn req_editor_279_shift_during_play_keeps_axis_motion() {
    let dir = TempDir::new().expect("project");
    let (mut session, cube) = playing_with_cube(&dir, Vec3::ZERO);
    session.set_game_input(false);
    session.set_selection(vec![cube]);
    session.gizmo_mode = GizmoMode::Translate;
    let mut h = harness_of(EditorShell::new(session));
    run_until(&mut h, |shell| shell.session.game_place(cube).is_some());
    let from = on_screen(h.state(), GAME_SHIFT + Vec3::X * 0.65);
    let to = from + egui::vec2(40., 20.);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.hover_at(from);
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    let at = moved_and_sent(&mut h.state_mut().session, cube);
    assert!(at.x > GAME_SHIFT.x + 0.1);
    assert_eq!((at.y, at.z), (0., 0.));
    h.state_mut().session.stop();
}
