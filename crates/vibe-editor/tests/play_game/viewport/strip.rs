//! Exercise the Play strip through the editor and a connected game (REQ-EDITOR-278).

use egui::{accesskit::Role, vec2, Event, Key, Modifiers, PointerButton};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use tempfile::TempDir;
use vibe_editor::shell::{install_theme, EditorShell};

use super::{inputs, playing, press_at, root_of, wait_for_input};
use crate::support::Shell;

pub(super) const BUTTON: &str = "The editor has the input Shift+F1 or a click here gives it to the game. Give the input to the game. Game camera Shift+F2";
pub(super) const STATUS: &str =
    "The game has the input Shift+F1 gives it back. Game camera Shift+F2";

pub(super) fn record_size(width: u32, height: u32, scale: f32) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("sizes.txt")
        .expect("size log");
    writeln!(file, "{width} {height} {scale}").expect("record the size");
}

fn sizes(h: &Shell) -> String {
    std::fs::read_to_string(root_of(&h.state().session).join("sizes.txt")).expect("sizes")
}

fn harness(dir: &TempDir, scale: f32, height: f32) -> Shell {
    let session = playing(dir, "viewport::program_for_the_viewport");
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, height))
        .with_pixels_per_point(scale)
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    h.run();
    h
}

fn handoff(h: &mut Shell) {
    h.key_press_modifiers(Modifiers::SHIFT, Key::F1);
    h.run();
}

fn check_layout(h: &mut Shell, scale: f32) {
    let view = &h.state().viewport;
    let rect = view.rect;
    let [w, height] = view.size_px;
    assert_eq!(w, (rect.width() * scale).round() as u32);
    assert_eq!(height, (rect.height() * scale).round() as u32);
    let status = h.get_by_label(STATUS);
    assert_eq!(status.accesskit_node().role(), Role::Label);
    let bounds = status.rect();
    assert_eq!(bounds.bottom(), rect.top());
    assert_eq!(bounds.center().x, rect.center().x);
    assert_eq!(bounds.height(), 24.0);
    h.state_mut().session.show_stats = true;
    h.state_mut().viewport.stats.adapter = "Fixture GPU".into();
    h.run();
    h.get_by_label(&format!("{w} × {height}  Fixture GPU"));
    h.get_by_label("Game --");
    h.get_by_label("Editor --");
    handoff(h);
    let button = h.get_by_label(BUTTON);
    assert_eq!(button.accesskit_node().role(), Role::Button);
    assert_eq!(button.rect(), bounds);
    assert_eq!(h.state().viewport.rect, rect);
    handoff(h);
    h.key_press(Key::Z);
    h.run();
    wait_for_input(&h.state().session, "key: Z");
    assert_eq!(sizes(h), format!("64 32 2\n{w} {height} {scale}\n"));
}

#[test]
fn req_editor_278_layout_stable_size_messages_and_statistics() {
    for scale in [1.0, 1.5, 2.0] {
        for height in [720.0, 752.0] {
            let dir = TempDir::new().expect("project");
            let mut h = harness(&dir, scale, height);
            check_layout(&mut h, scale);
            h.state_mut().session.stop();
        }
    }
}

fn focused(h: &Shell) -> bool {
    h.get_by_label_contains("Give the input to the game")
        .accesskit_node()
        .is_focused()
}

#[test]
fn req_editor_278_handoff_requires_a_fresh_key_and_shows_focus() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.0, 720.0);
    for key in [Key::Space, Key::Enter] {
        h.key_down(key);
        h.run();
        handoff(&mut h);
        assert!(!focused(&h));
        h.key_press(Key::Tab);
        h.run();
        assert!(focused(&h));
        let target = h.get_by_label(BUTTON).rect();
        assert!(h.output().shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Rect(r) if r.rect == target && r.stroke.width == 2.0
                && r.stroke_kind == egui::StrokeKind::Inside)));
        h.key_down(key);
        h.run();
        assert!(focused(&h));
        h.key_up(key);
        h.run();
        assert!(focused(&h));
        h.key_press(key);
        h.run();
        assert!(h.state().session.game_has_input());
        assert!(h.query_by_label(BUTTON).is_none());
    }
    handoff(&mut h);
    h.key_press(Key::Tab);
    h.run();
    assert!(focused(&h));
    h.state_mut().session.stop();
    h.run();
    assert!(h.query_by_label(BUTTON).is_none());
}

#[test]
fn req_editor_278_handoff_custom_shortcut_and_window_focus() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.5, 752.0);
    h.state_mut().session.preferences.play.release_keys = "Ctrl+Alt+G".into();
    h.event(Event::WindowFocused(false));
    h.run();
    h.event(Event::WindowFocused(true));
    h.run();
    assert!(!focused(&h));
    h.get_by_label_contains("Ctrl+Alt+G");
    let modifiers = Modifiers::CTRL | Modifiers::ALT;
    h.key_press_modifiers(modifiers, Key::G);
    h.run();
    assert!(h.state().session.game_has_input());
    h.key_press_modifiers(modifiers, Key::G);
    h.run();
    assert!(!focused(&h));
    assert!(!inputs(&h.state().session)
        .iter()
        .any(|s| s.contains("key: G")));
    h.state_mut().session.stop();
}

fn clicks(h: &mut Shell, at: egui::Pos2) {
    for button in [
        PointerButton::Primary,
        PointerButton::Secondary,
        PointerButton::Middle,
    ] {
        if !h.state().session.game_has_input() {
            handoff(h);
        }
        assert!(h.state().session.game_has_input());
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.run();
            assert!(!h.state().session.game_has_input());
        }
    }
}

#[test]
fn req_editor_278_handoff_strip_presses_and_releases_stay_out_of_the_game() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.0, 720.0);
    let at = h.get_by_label(STATUS).rect().center();
    let picture = h.state().viewport.rect.center();
    h.hover_at(picture);
    h.run();
    press_at(&mut h, picture, true);
    h.run();
    h.hover_at(at);
    h.run();
    press_at(&mut h, at, false);
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, 1.0),
        modifiers: Modifiers::NONE,
    });
    h.event(Event::Zoom(1.25));
    h.run();
    assert!(h.state().session.game_has_input());
    clicks(&mut h, at);
    wait_for_input(&h.state().session, "Focused(false)");
    let log = inputs(&h.state().session).join("\n");
    assert!(log.contains("PointerEntered\nPointerMoved"), "{log}");
    assert!(
        log.contains("PointerLeft\nMouseButton { button: Left, pressed: false }"),
        "{log}"
    );
    assert_eq!(log.matches("MouseButton").count(), 2);
    assert!(!log.contains("Scrolled"));
    h.get_by_label(BUTTON).click();
    h.run();
    assert!(h.state().session.game_has_input());
    h.state_mut().session.stop();
}

#[test]
fn req_editor_278_handoff_game_mouse_uses_the_displayed_frame_until_shown() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.5, 752.0);
    for extent in [vec2(1280., 752.), vec2(940., 568.), vec2(1350., 790.)] {
        h.set_size(extent);
        h.run();
        let wanted = h.state().viewport.size_px;
        if let Some((_, old)) = h.state().session.game_camera() {
            assert_ne!(old, wanted);
            // The game sends the new frame before acknowledging the next key.
            // Drain the channel but deliberately withhold show_game_frame.
            let (key, report) = if extent.x < 1000. {
                (Key::Z, "key: Z")
            } else {
                (Key::Y, "key: Y")
            };
            h.key_press(key);
            h.run();
            wait_for_input(&h.state().session, report);
            h.state_mut().session.update_game();
            point(&mut h, old);
            assert_eq!(h.state().session.game_camera().expect("last shown").1, old);
        }
        show_size(&mut h, wanted);
        point(&mut h, wanted);
    }
    h.state_mut().session.stop();
}

fn point(h: &mut Shell, [width, height]: [u32; 2]) {
    let at = h.state().viewport.rect.center();
    let before = inputs(&h.state().session).len();
    h.hover_at(at);
    h.run();
    h.hover_at(h.state().viewport.rect.center_top() - vec2(0., 8.));
    h.run();
    let start = std::time::Instant::now();
    loop {
        let log = inputs(&h.state().session);
        let last = log[before..].iter().find(|s| s.starts_with("PointerMoved"));
        if let Some(line) = last.filter(|_| log.last().is_some_and(|s| s == "PointerLeft")) {
            let (x, y) = line
                .strip_prefix("PointerMoved { x: ")
                .expect("x")
                .trim_end_matches(" }")
                .split_once(", y: ")
                .expect("y");
            assert!(
                (x.parse::<f32>().expect("x") - width as f32 * 0.5).abs() < 0.001,
                "{line}"
            );
            assert!(
                (y.parse::<f32>().expect("y") - height as f32 * 0.5).abs() < 0.001,
                "{line}"
            );
            return;
        }
        assert!(start.elapsed() < super::PATIENCE, "{log:?}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn req_editor_278_handoff_shift_released_once_and_no_repeat_toggle() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.0, 720.);
    h.event(Event::ModifiersChanged(Modifiers::SHIFT));
    h.step();
    h.key_down_modifiers(Modifiers::SHIFT, Key::F1);
    h.run();
    h.key_down_modifiers(Modifiers::SHIFT, Key::F1);
    h.run();
    assert!(!h.state().session.game_has_input());
    wait_for_input(&h.state().session, "Focused(false)");
    let log = inputs(&h.state().session).join("\n");
    assert_eq!(log.matches("ShiftLeft").count(), 2, "{log}");
    assert!(
        log.contains("ShiftLeft, pressed: false }\nFocused(false)"),
        "{log}"
    );
    assert!(!log.contains("F1"));
    h.state_mut().session.stop();
}

#[test]
fn req_editor_278_layout_hidden_strip_releases_and_restores_focus_and_size() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.0, 720.);
    let first = h.state().viewport.rect;
    handoff(&mut h);
    h.key_press(Key::Tab);
    h.run();
    assert!(focused(&h));
    let button = h.ctx.memory(|m| m.focused()).expect("button");
    h.set_size(vec2(1280., 168.));
    h.run();
    assert!(h.query_by_label_contains("Give the input").is_none());
    let picture = h.ctx.memory(|m| m.focused()).expect("picture");
    assert_ne!(picture, button);
    handoff(&mut h);
    assert!(h.state().session.game_has_input());
    assert!(h
        .query_by_label_contains("The game has the input")
        .is_none());
    h.state_mut().session.set_game_view([0, 150], 1.);
    h.state_mut().session.set_game_view([150, 0], 1.);
    h.set_size(vec2(1280., 720.));
    h.run();
    h.get_by_label(STATUS);
    assert_eq!(h.state().viewport.rect, first);
    h.key_press(Key::X);
    h.run();
    wait_for_input(&h.state().session, "key: X");
    for line in sizes(&h).lines() {
        assert!(line.split_whitespace().all(|value| value != "0"), "{line}");
    }
    handoff(&mut h);
    h.key_press(Key::Tab);
    h.run();
    assert!(focused(&h));
    h.state_mut().session.stop();
    h.run();
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(picture));
}

#[test]
fn req_editor_278_handoff_primary_click_needs_both_ends_inside() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1., 720.);
    let target = h.get_by_label(STATUS).rect();
    let inside = target.left_center() + vec2(1., 0.);
    let outside = target.left_center() - vec2(1., 0.);
    for (from, to) in [(inside, inside), (outside, inside), (inside, outside)] {
        h.hover_at(from);
        h.run();
        press_at(&mut h, from, true);
        h.run();
        h.hover_at(to);
        press_at(&mut h, to, false);
        h.run();
        assert!(!h.state().session.game_has_input());
    }
    h.state_mut().session.stop();
}

/// Change the available window space until the dock gives the requested pane width.
fn pane_width(h: &mut Shell, width: f32) {
    let mut window = 1280.;
    for _ in 0..12 {
        h.set_size(vec2(window, 752.));
        h.run();
        let actual = h.state().viewport.rect.width();
        if (actual - width).abs() < 0.05 {
            return;
        }
        window *= width / actual;
    }
    panic!("pane width {}", h.state().viewport.rect.width());
}

#[test]
fn req_editor_278_layout_wrapped_accesskit_order_and_secondary_clicks() {
    for scale in [1., 1.5, 2.] {
        let dir = TempDir::new().expect("project");
        let mut h = harness(&dir, scale, 752.);
        pane_width(&mut h, 364.);
        let keys = "Ctrl+Alt+G";
        h.state_mut().session.preferences.play.release_keys = keys.into();
        h.run();
        let label = STATUS.replace("Shift+F1", keys);
        let status = h.get_by_label(&label);
        assert_eq!(status.accesskit_node().role(), Role::Label);
        let target = status.rect();
        assert_eq!(target.height(), 48.);
        assert!(target.width() <= 360.);
        h.key_press_modifiers(Modifiers::CTRL | Modifiers::ALT, Key::G);
        h.run();
        let name = BUTTON.replace("Shift+F1", keys);
        let button = h.get_by_label(&name);
        assert_eq!(button.accesskit_node().role(), Role::Button);
        assert_eq!(target, button.rect());
        h.hover_at(target.center());
        h.run();
        for button in [PointerButton::Secondary, PointerButton::Middle] {
            for pressed in [true, false] {
                h.event(Event::PointerButton {
                    pos: target.center(),
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
                h.run();
                assert!(!h.state().session.game_has_input());
            }
        }
        h.state_mut().session.stop();
    }
}

fn reports_until(h: &mut Shell, key: Key) -> Vec<String> {
    h.key_press(key);
    h.run();
    wait_for_input(&h.state().session, &format!("key: {key:?}, pressed: false"));
    inputs(&h.state().session)
        .into_iter()
        .filter(|s| s.starts_with("Pointer"))
        .collect()
}

#[test]
fn req_editor_278_handoff_stationary_pointer_follows_resize_and_frame_swap_once() {
    let dir = TempDir::new().expect("project");
    let mut h = harness(&dir, 1.5, 752.);
    let first = h.state().viewport.size_px;
    show_size(&mut h, first);
    let at = h.state().viewport.rect.center();
    h.hover_at(at);
    h.run();
    let before = reports_until(&mut h, Key::A);
    h.set_size(vec2(1140., 720.));
    h.run();
    let rect = h.state().viewport.rect;
    assert!(rect.contains(at));
    let expected = |[w, height]: [u32; 2]| {
        let pixel = (at - rect.min) * (vec2(w as f32, height as f32) / rect.size());
        format!("PointerMoved {{ x: {:?}, y: {:?} }}", pixel.x, pixel.y)
    };
    let stretched = reports_until(&mut h, Key::B);
    assert_eq!(&stretched[before.len()..], [expected(first)]);
    let resized = h.state().viewport.size_px;
    show_size(&mut h, resized);
    let shown = reports_until(&mut h, Key::C);
    assert_eq!(&shown[stretched.len()..], [expected(resized)]);
    h.state_mut().session.stop();
}

fn show_size(h: &mut Shell, wanted: [u32; 2]) {
    let start = std::time::Instant::now();
    while h.state().session.game_camera().map(|(_, size)| size) != Some(wanted) {
        assert!(start.elapsed() < super::PATIENCE);
        h.state_mut().session.show_game_frame(|_, _| Ok(()));
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn req_editor_286_f8_never_opens_markers_with_either_play_owner() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = harness(&dir, 1.0, 752.0);
    for game in [true, false] {
        if h.state().session.game_has_input() != game {
            handoff(&mut h);
        }
        assert_eq!(h.state().session.game_has_input(), game);
        h.key_press(Key::F8);
        h.run();
        assert!(h.query_by_label_contains("Viewport markers (").is_none());
        assert!(h.state().viewport.markers.drawn.is_empty());
    }
    h.state_mut().session.stop();
}

mod camera;
