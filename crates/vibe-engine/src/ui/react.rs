//! How a menu reacts to the keys and the mouse of one frame (REQ-UI-003). Pure logic: the
//! system in `input.rs` reads the input and writes what this gives.

use super::{Menu, MenuLayout, MenuState};

/// The keys of a frame that a menu acts on: each true when the key went down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    /// Arrow up.
    pub up: bool,
    /// Arrow down.
    pub down: bool,
    /// Tab without Shift.
    pub next: bool,
    /// Tab with Shift.
    pub previous: bool,
    /// Enter or Space.
    pub accept: bool,
    /// Escape.
    pub back: bool,
}

/// The mouse in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pointer {
    /// Where the cursor is, in pixels, if the menu can know: the screen size is known and the
    /// cursor has been in the window.
    pub at: Option<[f32; 2]>,
    /// Whether the cursor moved in this frame.
    pub moved: bool,
    /// Whether the left button went down.
    pub went_down: bool,
    /// Whether the left button went up.
    pub went_up: bool,
}

/// What a menu does in a frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reaction {
    /// Its new state.
    pub state: MenuState,
    /// The name of the button that was pressed.
    pub pressed: Option<String>,
}

/// What the menu in front does with the input of a frame. `layout` is where it was drawn; a
/// menu whose layout is not known reacts to the keys only.
pub(crate) fn react(
    menu: &Menu,
    state: MenuState,
    layout: Option<&MenuLayout>,
    keys: Keys,
    pointer: Pointer,
) -> Reaction {
    let buttons: Vec<usize> = menu.buttons().collect();
    let Some(&first) = buttons.first() else {
        return Reaction {
            state: MenuState::default(),
            pressed: None,
        };
    };
    let mut state = MenuState {
        active: true,
        ..state
    };
    let focused = state.focused.filter(|item| buttons.contains(item));
    state.focused = Some(focused.unwrap_or(first));
    state.pressed = state.pressed.filter(|item| buttons.contains(item));
    move_focus(&mut state, &buttons, keys);
    let under = pointer.at.zip(layout);
    let under = under.and_then(|(at, layout)| layout.button_at(menu, at));
    let clicked = follow_pointer(&mut state, under, pointer);
    let name = |item: usize| menu.items[item].button_name().map(str::to_owned);
    let pressed = match (clicked, keys.accept, keys.back) {
        (Some(item), ..) => name(item),
        (None, true, _) => state.focused.and_then(name),
        (None, false, true) => menu.back.clone(),
        (None, false, false) => None,
    };
    Reaction { state, pressed }
}

/// Moves the focus by the keys, to the next or the previous button. Past the last button it
/// goes to the first, and the other way.
fn move_focus(state: &mut MenuState, buttons: &[usize], keys: Keys) {
    let steps = i64::from(keys.down || keys.next) - i64::from(keys.up || keys.previous);
    if steps == 0 {
        return;
    }
    let Some(at) = state
        .focused
        .and_then(|item| buttons.iter().position(|b| *b == item))
    else {
        return;
    };
    let count = buttons.len() as i64;
    let to = (at as i64 + steps).rem_euclid(count);
    state.focused = Some(buttons[to as usize]);
}

/// Follows the mouse: the button under the cursor gets the focus when the cursor moves or the
/// button goes down. A button is clicked when the left button goes down and up on it.
/// Returns the button that was clicked.
fn follow_pointer(state: &mut MenuState, under: Option<usize>, pointer: Pointer) -> Option<usize> {
    if (pointer.moved || pointer.went_down) && under.is_some() {
        state.focused = under;
    }
    if pointer.went_down {
        state.pressed = under;
    }
    if !pointer.went_up {
        return None;
    }
    let pressed = state.pressed.take();
    pressed.filter(|item| Some(*item) == under)
}

/// The state of a menu that does not take input: nothing is pressed, and it starts at its
/// first button when it takes input again, unless the game gives the focus to another.
pub(crate) fn rest(state: MenuState) -> MenuState {
    if !state.active {
        return state;
    }
    MenuState::default()
}
