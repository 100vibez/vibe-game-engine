//! The system that gives the input of a frame to the menu in front (REQ-UI-003, REQ-UI-004,
//! REQ-UI-009).

use vibe_core::ecs::{
    Commands, Entity, EventReader, EventWriter, OptionalRes, Query, Res, ResMut, Without,
};
use vibe_core::CursorGrab;
use vibe_input::{KeyCode, Keyboard, Mouse, MouseButton};
use vibe_renderer::{FixedView, Smoothing};

use super::react::{react, rest, Keys, Pointer};
use super::{Menu, MenuArea, MenuCommand, MenuFocusMoved, MenuInputFrom, MenuLayout};
use super::{MenuPressed, MenuState, MenuTexts, MenuWantsCursor, ScreenArea};
use crate::open_worlds::Staged;
use crate::render::{DisplayScale, RenderConfigResource, ScreenSize};

/// The keys that a menu that is not modal takes while it is in front, besides Escape when it
/// has a button for it.
const MENU_KEYS: [KeyCode; 5] = [
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::Tab,
    KeyCode::Enter,
    KeyCode::Space,
];

/// The menus, with their state if they have one yet. A menu of a scene that nobody sees yet
/// does not react.
type Menus<'w, 's> =
    Query<'w, 's, (Entity, &'static Menu, Option<&'static mut MenuState>), Without<Staged>>;

/// The input of a frame.
type Input<'w> = (ResMut<'w, Keyboard>, ResMut<'w, Mouse>);

/// The size of the last picture, the scale of the display and the configuration, with its
/// fixed view if it has one.
type Window<'w> = (
    OptionalRes<'w, ScreenSize>,
    OptionalRes<'w, DisplayScale>,
    OptionalRes<'w, RenderConfigResource>,
);

/// What the menus tell the game: the pressed buttons and the moves of the focus.
type Told<'w> = (
    EventWriter<'w, MenuPressed>,
    EventWriter<'w, MenuFocusMoved>,
);

/// Gives the keys and the mouse of the frame, and the [`MenuCommand`]s of the game, to the
/// menu in front, sends [`MenuPressed`] for a pressed button and [`MenuFocusMoved`] for a
/// move of the focus, and takes the input that the menu used from the game.
///
/// The menu in front is the one with the highest order of those that are shown and have a
/// button. The others do not react. The mouse is found against the layout of the menus at
/// the size of the last picture ([`ScreenSize`]), which is what the player saw, and for a menu
/// in the pixels of the fixed view, where the view was shown in it ([`MenuArea`]).
pub(crate) fn take_menu_input(
    (mut keyboard, mut mouse): Input<'_>,
    (screen, scale, config): Window<'_>,
    (mut menus, mut commands): (Menus<'_, '_>, Commands),
    mut asked: EventReader<MenuCommand>,
    mut told: Told<'_>,
    (mut cursor, mut texts): (ResMut<MenuWantsCursor>, ResMut<MenuTexts>),
) {
    let in_front = menus
        .iter()
        .filter(|(_, menu, _)| menu.takes_input())
        .max_by_key(|(entity, menu, _)| (menu.order, *entity))
        .map(|(entity, ..)| entity);
    let window = screen.get().map(|size| ScreenArea {
        size: [size.width, size.height],
        scale: scale.get().copied().unwrap_or_default().0,
    });
    let view = config
        .get()
        .and_then(|config| fixed_view(&config.0.smoothing));
    let frame = Frame {
        keys: keys_of(&keyboard).and(keys_asked(asked.read())),
        pointer: pointer_of(&mouse, window.is_some()),
        window,
        view,
    };
    for (entity, menu, state) in menus.iter_mut() {
        let before = state.as_deref().copied().unwrap_or_default();
        let after = if Some(entity) == in_front {
            let input = (&mut *keyboard, &mut *mouse);
            let layout = frame.layout_of(menu, &mut texts);
            in_front_reacts((entity, menu, before), (&frame, layout), input, &mut told)
        } else {
            rest(before)
        };
        match state {
            Some(mut state) if *state != after => *state = after,
            Some(_) => {}
            None => commands.insert(entity, after),
        }
    }
    let wants = in_front.is_some();
    if cursor.0 != wants {
        cursor.0 = wants;
    }
}

/// What the menu in front reacts to in a frame.
struct Frame {
    keys: Keys,
    pointer: Pointer,
    window: Option<ScreenArea>,
    view: Option<FixedView>,
}

impl Frame {
    /// What a menu is laid out in, and its layout there. `None` without a picture.
    fn layout_of(&self, menu: &Menu, texts: &mut MenuTexts) -> Option<(MenuArea, MenuLayout)> {
        let area = MenuArea::of(menu.units, self.window?, self.view);
        Some((area, MenuLayout::of(menu, area.screen, texts)))
    }
}

/// The menu in front reacts to the frame: it sends what it tells the game, takes what it used
/// and gives its new state.
fn in_front_reacts(
    (entity, menu, before): (Entity, &Menu, MenuState),
    (frame, laid_out): (&Frame, Option<(MenuArea, MenuLayout)>),
    (keyboard, mouse): (&mut Keyboard, &mut Mouse),
    (pressed, moved): &mut Told<'_>,
) -> MenuState {
    let (area, layout) = laid_out.unzip();
    let pointer = Pointer {
        at: frame
            .pointer
            .at
            .zip(area)
            .map(|(at, area)| area.from_window(at)),
        ..frame.pointer
    };
    let reaction = react(menu, before, layout.as_ref(), frame.keys, pointer);
    if let Some((from, by)) = reaction.moved {
        let to = reaction.state.focused.unwrap_or(from);
        let menu = entity;
        moved.send(MenuFocusMoved { menu, from, to, by });
    }
    if let Some((button, by)) = reaction.pressed {
        let menu = entity;
        pressed.send(MenuPressed { menu, button, by });
    }
    let over = layout
        .zip(pointer.at)
        .is_some_and(|(l, at)| l.panel.contains(at));
    let holds = before.pressed.is_some() || reaction.state.pressed.is_some();
    take_input(menu, (keyboard, mouse), over || holds);
    reaction.state
}

/// Suspends the held cursor while a menu takes the input, so that it is shown and free, and
/// ends the suspension when no menu does. Runs right after [`take_menu_input`], so the
/// systems of the phase `Update` see the cursor as the window shows it in the frame.
pub(crate) fn free_cursor_for_menu(wants: Res<MenuWantsCursor>, mut grab: ResMut<CursorGrab>) {
    if grab.is_suspended() != wants.0 {
        grab.set_suspended(wants.0);
    }
}

/// The fixed view of a configuration, if it has one.
pub(crate) fn fixed_view(smoothing: &Smoothing) -> Option<FixedView> {
    match smoothing {
        Smoothing::FixedView(view) => Some(*view),
        _ => None,
    }
}

/// The keys of the frame that a menu acts on.
fn keys_of(keyboard: &Keyboard) -> Keys {
    let shift = keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight);
    let tab = keyboard.just_pressed(KeyCode::Tab);
    Keys {
        up: keyboard.just_pressed(KeyCode::ArrowUp),
        down: keyboard.just_pressed(KeyCode::ArrowDown),
        next: tab && !shift,
        previous: tab && shift,
        accept: keyboard.just_pressed(KeyCode::Enter) || keyboard.just_pressed(KeyCode::Space),
        back: keyboard.just_pressed(KeyCode::Escape),
        from: MenuInputFrom::Keyboard,
    }
}

/// The keys that the commands of the game stand for.
fn keys_asked<'a>(commands: impl Iterator<Item = &'a MenuCommand>) -> Keys {
    let mut keys = Keys::none(MenuInputFrom::Game);
    for command in commands {
        match command {
            MenuCommand::Previous => keys.previous = true,
            MenuCommand::Next => keys.next = true,
            MenuCommand::Press => keys.accept = true,
            MenuCommand::Back => keys.back = true,
        }
    }
    keys
}

/// The mouse of the frame. The place of the cursor is not known without the screen size.
fn pointer_of(mouse: &Mouse, screen_known: bool) -> Pointer {
    let (x, y) = mouse.position();
    Pointer {
        at: screen_known.then_some([x, y]),
        moved: mouse.delta() != (0.0, 0.0),
        went_down: mouse.just_pressed(MouseButton::Left),
        went_up: mouse.just_released(MouseButton::Left),
    }
}

/// Takes from the game what the menu in front uses: everything for a modal menu, otherwise
/// its keys, and the left button while the cursor is over the panel or holds a button.
fn take_input(menu: &Menu, (keyboard, mouse): (&mut Keyboard, &mut Mouse), mouse_used: bool) {
    if menu.modal {
        keyboard.take_all();
        mouse.take_all();
        return;
    }
    for key in MENU_KEYS {
        keyboard.take(key);
    }
    if menu.back.is_some() {
        keyboard.take(KeyCode::Escape);
    }
    if mouse_used {
        mouse.take(MouseButton::Left);
    }
}
