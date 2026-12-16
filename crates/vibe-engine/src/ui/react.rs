//! How a menu reacts to the keys and the mouse of one frame (REQ-UI-003, REQ-UI-009). Pure
//! logic: the system in `input.rs` reads the input and writes what this gives.

use super::{Menu, MenuInputFrom, MenuLayout, MenuState};

/// The keys of a frame that a menu acts on: each true when the key went down, or when the
/// game sent the [`MenuCommand`](super::MenuCommand) that does the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Where they came from: the keyboard, or the game when the keyboard gave none.
    pub from: MenuInputFrom,
}

impl Keys {
    /// No key, from `from`.
    pub(crate) const fn none(from: MenuInputFrom) -> Self {
        Self {
            up: false,
            down: false,
            next: false,
            previous: false,
            accept: false,
            back: false,
            from,
        }
    }

    /// Whether no key went down.
    fn is_none(self) -> bool {
        self == Self::none(self.from)
    }

    /// The keys of both. They are from `self` when it has one, otherwise from `other`.
    pub(crate) fn and(self, other: Self) -> Self {
        Self {
            up: self.up || other.up,
            down: self.down || other.down,
            next: self.next || other.next,
            previous: self.previous || other.previous,
            accept: self.accept || other.accept,
            back: self.back || other.back,
            from: if self.is_none() {
                other.from
            } else {
                self.from
            },
        }
    }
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
    /// The name of the button that was pressed, and what pressed it.
    pub pressed: Option<(String, MenuInputFrom)>,
    /// The button that had the focus and what moved it, when the focus is on another button
    /// at the end of the frame.
    pub moved: Option<(usize, MenuInputFrom)>,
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
            moved: None,
        };
    };
    let mut state = MenuState {
        active: true,
        ..state
    };
    let focused = state.focused.filter(|item| buttons.contains(item));
    let start = focused.unwrap_or(first);
    state.focused = Some(start);
    state.pressed = state.pressed.filter(|item| buttons.contains(item));
    move_focus(&mut state, &buttons, keys);
    let mut by = keys.from;
    let under = pointer.at.zip(layout);
    let under = under.and_then(|(at, layout)| layout.button_at(menu, at));
    let by_keys = state.focused;
    let clicked = follow_pointer(&mut state, under, pointer);
    if state.focused != by_keys {
        by = MenuInputFrom::Mouse;
    }
    let moved = (state.focused != Some(start)).then_some((start, by));
    let pressed = pressed_button(menu, &state, clicked, keys);
    Reaction {
        state,
        pressed,
        moved,
    }
}

/// The button that the mouse clicked, or that the keys pressed.
fn pressed_button(
    menu: &Menu,
    state: &MenuState,
    clicked: Option<usize>,
    keys: Keys,
) -> Option<(String, MenuInputFrom)> {
    let name = |item: usize| menu.items[item].button_name().map(str::to_owned);
    match (clicked, keys.accept, keys.back) {
        (Some(item), ..) => name(item).map(|name| (name, MenuInputFrom::Mouse)),
        (None, true, _) => state.focused.and_then(name).map(|name| (name, keys.from)),
        (None, false, true) => menu.back.clone().map(|name| (name, keys.from)),
        (None, false, false) => None,
    }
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
