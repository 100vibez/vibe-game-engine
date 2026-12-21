//! Exercise the real input router and a delayed game connection without a window.
use super::super::viewport::{inputs, wait_for_input};
use super::*;
use egui::{Key, Modifiers};

fn key(h: &mut Shell, key: Key) {
    h.key_press_modifiers(Modifiers::SHIFT, key);
    h.run();
}

fn playing(dir: &TempDir, at: Vec3) -> (Shell, Uuid) {
    let (session, id) = playing_with_cube(dir, at);
    let mut h = harness_of(EditorShell::new(session));
    h.set_size(egui::vec2(1800., 950.));
    run_until(&mut h, |s| s.session.game_camera().is_some());
    key(&mut h, Key::F1);
    (h, id)
}

#[test]
fn req_editor_295_label_waits_for_the_frame_and_the_button_returns_to_game() {
    let dir = TempDir::new().expect("dir");
    let (mut h, _) = playing(&dir, Vec3::ZERO);
    let before = h.state().session.camera.position();
    key(&mut h, Key::F2);
    assert!(h.query_by_label("Game camera Shift+F2").is_some());
    wait_label(&mut h, "Editor camera Shift+F2");
    h.get_by_label("Editor camera Shift+F2").click();
    h.run();
    wait_label(&mut h, "Game camera Shift+F2");
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    key(&mut h, Key::F1);
    assert!(h.state().session.game_has_input());
    wait_label(&mut h, "Game camera Shift+F2");
    h.state_mut().session.stop();
    assert_eq!(h.state().session.camera.position(), before);
}

fn wait_label(h: &mut Shell, label: &str) {
    let start = Instant::now();
    while h.query_by_label(label).is_none() {
        assert!(start.elapsed() < PATIENCE, "waiting for {label}");
        h.state_mut().session.show_game_frame(|_, _| Ok(()));
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.run();
}

#[test]
fn req_editor_295_focus_reaches_an_unseen_cube_and_the_view_survives_restart_and_resize() {
    let dir = TempDir::new().expect("dir");
    let at = Vec3::X * 40.;
    let (mut h, id) = playing(&dir, at);
    let before = edits(&h.state().session).len();
    h.state_mut().session.set_selection(vec![id]);
    run_until(&mut h, |s| s.session.game_place(id).is_some());
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    let centre = h.state().viewport.rect.center();
    h.hover_at(centre);
    h.run();
    h.key_press(Key::F);
    h.run();
    run_until(&mut h, |s| {
        s.session
            .game_camera()
            .is_some_and(|(v, _)| v.position().x > 30.)
    });
    let get = |s: &EditorShell| s.session.game_camera().expect("picture").0.position();
    let place = get(h.state());
    assert!(on_screen(h.state(), at + GAME_SHIFT).distance(centre) < 1.);
    assert_eq!(edits(&h.state().session).len(), before);
    h.state_mut().session.set_selection(vec![]);
    click(&mut h, centre);
    run_until(&mut h, |s| s.session.selection() == [id]);
    assert!(h.state_mut().session.restart_scene());
    h.set_size(egui::vec2(1700., 850.));
    h.run();
    key(&mut h, Key::F2);
    wait_label(&mut h, "Game camera Shift+F2");
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    assert_eq!(get(h.state()), place);
    h.state_mut().session.stop();
}

fn gesture(h: &mut Shell, button: egui::PointerButton, mods: Modifiers) {
    let at = h.state().viewport.rect.center();
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button,
        modifiers: mods,
    };
    h.hover_at(at);
    h.run();
    h.event(egui::Event::ModifiersChanged(mods));
    h.event(press(at, true));
    h.step();
    let end = at + egui::vec2(23., 26.);
    h.hover_at(end);
    h.event(egui::Event::ModifiersChanged(mods));
    h.step();
    h.event(press(end, false));
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

fn moved(h: &mut Shell, button: egui::PointerButton, mods: Modifiers) -> vibe_renderer::CameraView {
    let view = |s: &EditorShell| s.session.game_camera().expect("camera").0;
    let before = view(h.state());
    gesture(h, button, mods);
    run_until(h, |s| view(s) != before);
    view(h.state())
}

#[test]
fn req_editor_295_orbit_pan_zoom_fly_and_focus_loss_keep_the_tools_and_scene() {
    use egui::PointerButton::{Middle, Primary, Secondary};
    let dir = TempDir::new().expect("dir");
    let (mut h, _) = playing(&dir, Vec3::ZERO);
    let initial = h.state().session.camera.position();
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    wait_for_input(&h.state().session, "Focused(false)");
    let reports = inputs(&h.state().session);
    moved(&mut h, Primary, Modifiers::ALT);
    moved(&mut h, Middle, Modifiers::ALT);
    moved(&mut h, Secondary, Modifiers::ALT);
    moved(&mut h, Secondary, Modifiers::NONE);
    assert_eq!(inputs(&h.state().session), reports);
    h.event(egui::Event::WindowFocused(false));
    h.run();
    assert!(h.query_by_label("Editor camera Shift+F2").is_some());
    assert_eq!(h.state().session.camera.position(), initial);
    assert!(edits(&h.state().session).is_empty());
    h.state_mut().session.stop();
}

#[test]
fn req_editor_295_plane_pans_and_zooms_without_turning() {
    let dir = TempDir::new().expect("dir");
    let mut session = session_playing_with(&dir, Some(GAME));
    assert!(session.set_2d(true));
    let mut h = harness_of(EditorShell::new(play_in_viewport(session)));
    h.set_size(egui::vec2(1800., 950.));
    run_until(&mut h, |s| s.session.game_camera().is_some());
    key(&mut h, Key::F1);
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    let pan = moved(&mut h, egui::PointerButton::Secondary, Modifiers::NONE);
    let zoom = moved(&mut h, egui::PointerButton::Secondary, Modifiers::ALT);
    for v in [pan, zoom] {
        assert!(!v.is_perspective());
        assert_eq!(v.rotation(), glam::Quat::IDENTITY);
    }
    assert_ne!(pan.height_at_unit_depth(), zoom.height_at_unit_depth());
    h.state_mut().session.stop();
}

#[test]
fn req_editor_295_flying_uses_q_and_e_without_switching_tool() {
    let dir = TempDir::new().expect("dir");
    let (mut h, _) = playing(&dir, Vec3::ZERO);
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    h.get_by_label("Move tool").click();
    h.run();
    let pos = h.state().viewport.rect.center();
    let hold = |pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Secondary,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(pos);
    h.run();
    h.event(hold(true));
    h.step();
    for k in [Key::E, Key::Q] {
        h.key_down(k);
        h.step();
        h.key_up(k);
        h.step();
        assert_eq!(h.state().session.gizmo_mode, GizmoMode::Translate);
    }
    h.event(hold(false));
    h.run();
    h.key_press(Key::E);
    h.run();
    assert_ne!(h.state().session.gizmo_mode, GizmoMode::Translate);
    h.state_mut().session.stop();
}

#[test]
fn req_editor_295_switch_ends_an_editor_camera_drag_as_one_undo() {
    let dir = TempDir::new().expect("dir");
    let (mut h, id) = playing(&dir, Vec3::ZERO);
    h.state_mut().session.set_selection(vec![id]);
    run_until(&mut h, |s| s.session.game_place(id).is_some());
    key(&mut h, Key::F2);
    wait_label(&mut h, "Editor camera Shift+F2");
    h.get_by_label("Move tool").click();
    h.run();
    let size = (GAME_CAMERA - GAME_SHIFT).length() * 0.15;
    let from = on_screen(h.state(), GAME_SHIFT + Vec3::X * size * 0.4);
    let primary = |pos, pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(from);
    h.run();
    h.event(primary(from, true));
    h.run();
    for i in 1..=4 {
        h.hover_at(from + egui::vec2(i as f32 * 10., 0.));
        h.run();
    }
    let position = moved_and_sent(&mut h.state_mut().session, id);
    assert!(position.x > GAME_SHIFT.x + 0.1);
    key(&mut h, Key::F2);
    let end = from + egui::vec2(80., 0.);
    h.hover_at(end);
    h.run();
    h.event(primary(end, false));
    h.run();
    let s = &mut h.state_mut().session;
    let get = |s: &EditorSession| {
        s.active_document()
            .expect("scene")
            .get_entity(id)
            .expect("cube")
            .transform
            .position
    };
    assert_eq!(get(s), position);
    assert!(s.undo());
    assert_eq!(get(s), Vec3::ZERO);
    s.stop();
}
