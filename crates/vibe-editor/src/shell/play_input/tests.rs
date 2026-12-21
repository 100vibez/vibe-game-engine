//! The routing of the input between the editor and a game in the Viewport (REQ-EDITOR-251,
//! REQ-EDITOR-252), event by event, without a game.

use super::*;

/// A Viewport of 200 × 100 points at (100, 50), at 2 pixels to a point.
const AREA: Area = Area {
    rect: egui::Rect {
        min: egui::pos2(100.0, 50.0),
        max: egui::pos2(300.0, 150.0),
    },
    scale: 2.0,
    frame: None,
};

fn release() -> egui::KeyboardShortcut {
    egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::F1)
}

/// Routing with the input at the game (`true`) or at the editor, in a frame whose events
/// leave the window without the focus when they lose it.
fn routing(game_has_input: bool) -> PlayInput {
    PlayInput {
        has_input: game_has_input,
        ..PlayInput::default()
    }
}

/// Routes `events` as one frame, as [`PlayInput::take`] does.
fn route_frame(input: &mut PlayInput, events: Vec<egui::Event>) -> (Vec<egui::Event>, Vec<Step>) {
    let mut state = egui::InputState::default();
    state.events = events;
    let steps = input.take(&mut state, AREA, release());
    (state.events, steps)
}

/// Routes `events`, and gives which the editor kept and the steps.
fn route(input: &mut PlayInput, events: &[egui::Event]) -> (Vec<bool>, Vec<Step>) {
    let mut steps = Vec::new();
    let kept = events
        .iter()
        .map(|event| input.event(event, AREA, release(), &mut steps))
        .collect();
    (kept, steps)
}

fn key(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    }
}

fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

const W_DOWN: Step = Step::Send(WindowReport::Key {
    key: KeyCode::W,
    pressed: true,
});

const W_UP: Step = Step::Send(WindowReport::Key {
    key: KeyCode::W,
    pressed: false,
});

#[test]
fn req_editor_251_keys_go_to_the_game_only_while_it_has_the_input() {
    let w = key(egui::Key::W, true, egui::Modifiers::NONE);
    let text = egui::Event::Text("w".to_owned());

    let (kept, steps) = route(&mut routing(true), &[w.clone(), text.clone()]);
    assert_eq!(kept, [false, false], "the editor sees neither");
    assert_eq!(steps, [W_DOWN]);

    let (kept, steps) = route(&mut routing(false), &[w, text]);
    assert_eq!(kept, [true, true], "the editor has them");
    assert!(steps.is_empty(), "{steps:?}");
}

#[test]
fn req_editor_251_a_held_key_is_sent_once() {
    let mut input = routing(true);
    let repeat = egui::Event::Key {
        key: egui::Key::W,
        physical_key: Some(egui::Key::W),
        pressed: true,
        repeat: true,
        modifiers: egui::Modifiers::NONE,
    };
    let down = key(egui::Key::W, true, egui::Modifiers::NONE);
    let up = key(egui::Key::W, false, egui::Modifiers::NONE);
    let (_, steps) = route(&mut input, &[down.clone(), repeat, down, up]);
    assert_eq!(steps, [W_DOWN, W_UP]);
}

#[test]
fn req_editor_251_the_pointer_in_the_viewport_is_in_pixels_of_the_viewport() {
    let mut input = routing(true);
    let moves = [
        egui::Event::PointerMoved(egui::pos2(10.0, 10.0)),
        egui::Event::PointerMoved(egui::pos2(110.0, 60.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        },
        egui::Event::PointerMoved(egui::pos2(400.0, 60.0)),
    ];
    let (kept, steps) = route(&mut input, &moves);
    assert_eq!(kept, [true; 4], "the editor follows the pointer too");
    assert_eq!(
        steps,
        [
            Step::Send(WindowReport::PointerEntered),
            Step::Send(WindowReport::PointerMoved { x: 20.0, y: 20.0 }),
            Step::Send(WindowReport::Scrolled {
                x: 0.0,
                y: 1.0,
                unit: vibe_core::ScrollUnit::Lines,
                phase: vibe_core::TouchPhase::Moved
            }),
            Step::Send(WindowReport::PointerLeft),
        ]
    );
}

#[test]
fn req_editor_252_the_release_keys_give_the_input_back_and_the_game_lets_go_of_its_keys() {
    let mut input = routing(true);
    let shift = egui::Modifiers::SHIFT;
    let w = key(egui::Key::W, true, egui::Modifiers::NONE);
    let mut steps = Vec::new();
    input.event(&w, AREA, release(), &mut steps);
    input.follow_modifiers(shift, &mut steps);
    let shift_down = Step::Send(WindowReport::Key {
        key: KeyCode::ShiftLeft,
        pressed: true,
    });
    assert_eq!(steps, [W_DOWN, shift_down]);

    let (kept, steps) = route(&mut input, &[key(egui::Key::F1, true, shift)]);
    assert_eq!(
        kept,
        [false],
        "the release keys do not reach the game or the editor"
    );
    let shift_up = Step::Send(WindowReport::Key {
        key: KeyCode::ShiftLeft,
        pressed: false,
    });
    assert_eq!(steps, [W_UP, shift_up, Step::Give(false)]);
    assert!(!input.has_input);

    let (kept, _) = route(
        &mut input,
        &[key(egui::Key::W, true, egui::Modifiers::NONE)],
    );
    assert_eq!(kept, [true], "the editor has the keys again");
}

#[test]
fn req_editor_252_f1_without_shift_goes_to_the_game() {
    let f1 = key(egui::Key::F1, true, egui::Modifiers::NONE);
    let (_, steps) = route(&mut routing(true), &[f1]);
    let f1_down = Step::Send(WindowReport::Key {
        key: KeyCode::F1,
        pressed: true,
    });
    assert_eq!(steps, [f1_down]);
}

#[test]
fn req_editor_252_a_click_outside_the_viewport_and_the_loss_of_the_focus_give_the_input_back() {
    let outside = egui::pos2(20.0, 20.0);
    let (kept, steps) = route(&mut routing(true), &[press(outside, true)]);
    assert_eq!(kept, [true], "the click works in the editor");
    assert_eq!(steps, [Step::Give(false)]);

    let lost = vec![egui::Event::WindowFocused(false)];
    let (kept, steps) = route_frame(&mut routing(true), lost.clone());
    assert_eq!((kept, steps), (lost.clone(), vec![Step::Give(false)]));
    let (_, steps) = route_frame(&mut routing(false), lost);
    assert!(steps.is_empty(), "the editor has the input already");
}

#[test]
fn req_editor_252_a_click_into_the_viewport_stays_with_the_editor_and_the_release_keys_play() {
    let mut input = routing(false);
    let inside = egui::pos2(150.0, 100.0);
    let (kept, steps) = route(&mut input, &[press(inside, true), press(inside, false)]);
    assert_eq!(kept, [true, true], "the editor's tools get the click");
    assert!(steps.is_empty(), "the game gets nothing: {steps:?}");
    assert!(!input.has_input);

    let shift = egui::Modifiers::SHIFT;
    let (kept, steps) = route(&mut input, &[key(egui::Key::F1, true, shift)]);
    assert_eq!(
        kept,
        [false],
        "the release keys reach no shortcut of the editor"
    );
    assert_eq!(steps, [Step::Give(true)]);
    assert!(input.has_input);
    let mut steps = Vec::new();
    input.follow_modifiers(shift, &mut steps);
    assert!(
        steps.is_empty(),
        "the game is not told the Shift of the keys"
    );

    let (_, steps) = route(&mut input, &[press(inside, true)]);
    let button = Step::Send(WindowReport::MouseButton {
        button: MouseButton::Left,
        pressed: true,
    });
    assert_eq!(steps, [button], "now the game gets the click");
}

#[test]
fn req_editor_251_the_motion_of_the_mouse_goes_to_the_game_while_it_has_the_input() {
    let motion = egui::Event::MouseMoved(egui::vec2(3.0, -1.0));
    let (_, steps) = route(&mut routing(true), std::slice::from_ref(&motion));
    let raw = WindowReport::RawMotion { x: 3.0, y: -1.0 };
    assert_eq!(steps, [Step::Send(raw)]);
    let (_, steps) = route(&mut routing(false), &[motion]);
    assert!(steps.is_empty());
}

#[test]
fn req_editor_252_a_focus_lost_and_found_again_in_one_frame_keeps_the_input_at_the_game() {
    let flicker = vec![
        egui::Event::WindowFocused(false),
        egui::Event::WindowFocused(true),
    ];
    let (kept, steps) = route_frame(&mut routing(true), flicker);
    assert_eq!(kept.len(), 2);
    assert!(steps.is_empty(), "{steps:?}");

    let lost = vec![egui::Event::WindowFocused(false)];
    let (_, steps) = route_frame(&mut routing(true), lost);
    assert_eq!(steps, [Step::Give(false)]);
}
