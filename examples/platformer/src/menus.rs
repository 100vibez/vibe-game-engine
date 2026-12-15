//! The title screen, the pause menu and the message after the flag: menus of the engine
//! (`vibe_engine::ui`), with the look of [`crate::pixel_look`].
//!
//! The engine moves the focus with the arrows and Tab, presses with Enter, Space or the
//! mouse, and Escape presses Resume. The menus are not modal: they take only the keys that
//! they use, so the game sees W and S and moves the focus with them too
//! ([`focus_with_w_and_s`]). While a menu is shown, the systems of the character do
//! nothing. The game shows the menus of its [`Mode`], acts on the pressed buttons and plays
//! a sound when the focus moves and when a button is pressed.

use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;

use crate::mode::{leave_level, Leaving, Mode, Round};
use crate::pixel_look::{Look, Placed};
use crate::sound::{self, Effect};

/// The names of the buttons, which [`MenuPressed`] gives.
pub const START: &str = "start";
pub const QUIT: &str = "quit";
pub const RESUME: &str = "resume";
pub const RESTART: &str = "restart";
pub const TO_TITLE: &str = "title";

/// The name of the game, on the title screen.
pub const TITLE: &str = "PLATFORMER";

/// The line of help under the title menu.
pub const HELP: &str = "ARROWS OR A/D: RUN    SPACE: JUMP    ESC: PAUSE";

/// A menu or a text of the title screen.
#[derive(Debug)]
pub struct TitleScreen;
component!(TitleScreen);

/// The pause menu.
#[derive(Debug)]
pub struct PauseMenu;
component!(PauseMenu);

/// The message after the flag.
#[derive(Debug)]
pub struct ClearedMessage;
component!(ClearedMessage);

/// The button that had the focus in the last frame, to hear when the focus moves.
#[derive(Debug, Default)]
pub struct HeardFocus(Option<usize>);
component!(HeardFocus);

/// Set when the player pressed Quit on the title screen. [`crate::EndOnQuit`] ends the
/// program then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuitAsked(pub bool);
resource!(QuitAsked);

/// Puts the menus and the texts into the world, each shown in its mode.
pub(crate) fn spawn_menus(mut commands: Commands) {
    let placed = |look, x, y| Placed {
        look,
        offset: [x, y],
    };
    let text = |line: &str| TextOnScreen::new(line).at(ScreenPlace::Center, [0.0; 2]);
    commands.spawn((TitleScreen, placed(Look::Title, 0.0, -64.0), text(TITLE)));
    commands.spawn((TitleScreen, placed(Look::Help, 0.0, 108.0), text(HELP)));
    let title_menu = Menu::new()
        .button(START, "START")
        .button(QUIT, "QUIT")
        .without_panel()
        .with_modal(false);
    let buttons = placed(Look::Buttons, 0.0, 28.0);
    commands.spawn((TitleScreen, buttons, title_menu, HeardFocus::default()));
    let pause = Menu::new()
        .label("PAUSED")
        .button(RESUME, "RESUME")
        .button(RESTART, "RESTART")
        .button(TO_TITLE, "QUIT TO TITLE")
        .with_back(RESUME)
        .with_modal(false)
        .with_order(1)
        .with_visible(false);
    let panel = placed(Look::Panel, 0.0, 0.0);
    commands.spawn((PauseMenu, panel, pause, HeardFocus::default()));
    let cleared = Menu::new().label(cleared_text(0.0)).with_visible(false);
    commands.spawn((ClearedMessage, placed(Look::Panel, 0.0, -24.0), cleared));
}

/// The message after the flag, with the time of the run.
#[must_use]
pub fn cleared_text(seconds: f32) -> String {
    format!("LEVEL CLEAR!\nTIME {seconds:.1}")
}

/// The menus and the texts of each mode.
type Shown<'w, 's> = (
    Query<'w, 's, &'static mut Menu, With<TitleScreen>>,
    Query<'w, 's, &'static mut TextOnScreen, With<TitleScreen>>,
    Query<'w, 's, &'static mut Menu, (With<PauseMenu>, Without<TitleScreen>)>,
    Query<
        'w,
        's,
        &'static mut Menu,
        (
            With<ClearedMessage>,
            Without<TitleScreen>,
            Without<PauseMenu>,
        ),
    >,
);

/// Shows the menus and the texts of the mode, and hides the others.
pub(crate) fn show_menus(
    mode: Res<Mode>,
    round: Res<Round>,
    (mut title_menus, mut title_texts, mut pause, mut cleared): Shown<'_, '_>,
) {
    let show = |visible: &mut bool, wanted: bool| {
        if *visible != wanted {
            *visible = wanted;
        }
    };
    let title = *mode == Mode::Title;
    title_menus
        .iter_mut()
        .for_each(|mut m| show(&mut m.visible, title));
    title_texts
        .iter_mut()
        .for_each(|mut t| show(&mut t.visible, title));
    let paused = *mode == Mode::Paused;
    pause
        .iter_mut()
        .for_each(|mut m| show(&mut m.visible, paused));
    let at_flag = *mode == Mode::Cleared;
    for mut message in &mut cleared {
        show(&mut message.visible, at_flag);
        let text = cleared_text(round.played);
        if at_flag && message.items.first().map(|item| item.text()) != Some(text.as_str()) {
            message.items = Menu::new().label(text).items;
        }
    }
}

/// Acts on a pressed button: starts, pauses, goes on, starts again, goes to the title or
/// asks to end the program. Each press plays a sound.
pub(crate) fn act_on_buttons(
    mut pressed: EventReader<MenuPressed>,
    mut mode: ResMut<Mode>,
    mut quit: ResMut<QuitAsked>,
    mut commands: Commands,
    leaving: Leaving<'_, '_>,
) {
    for event in pressed.read() {
        sound::play(&mut commands, Effect::MenuSelect);
        let next = match event.button.as_str() {
            START | RESTART => Mode::Playing,
            RESUME => {
                *mode = Mode::Playing;
                continue;
            }
            TO_TITLE => Mode::Title,
            QUIT => {
                quit.0 = true;
                continue;
            }
            _ => continue,
        };
        leave_level(&mut commands, &leaving);
        *mode = next;
    }
}

/// Esc in the level pauses the game. In the pause menu, the engine gives Esc to the menu,
/// which presses Resume.
pub(crate) fn pause_on_escape(
    keyboard: Res<Keyboard>,
    mut mode: ResMut<Mode>,
    mut commands: Commands,
) {
    if *mode == Mode::Playing && keyboard.just_pressed(KeyCode::Escape) {
        *mode = Mode::Paused;
        sound::play(&mut commands, Effect::Pause);
    }
}

/// W and S move the focus of the menu in front, as the arrows do.
pub(crate) fn focus_with_w_and_s(
    keyboard: Res<Keyboard>,
    mut menus: Query<(&Menu, &mut MenuState)>,
) {
    let steps =
        i64::from(keyboard.just_pressed(KeyCode::S)) - i64::from(keyboard.just_pressed(KeyCode::W));
    if steps == 0 {
        return;
    }
    let front = menus
        .iter_mut()
        .filter(|(menu, state)| menu.takes_input() && state.is_active())
        .max_by_key(|(menu, _)| menu.order);
    let Some((menu, mut state)) = front else {
        return;
    };
    let buttons: Vec<usize> = menu.buttons().collect();
    let at = state
        .focused()
        .and_then(|item| buttons.iter().position(|b| *b == item));
    let to = at.map_or(0, |at| (at as i64 + steps).rem_euclid(buttons.len() as i64));
    state.focus(buttons[to as usize]);
}

/// A sound when the focus of a menu moves to another button, by the keys or the mouse. A
/// menu that comes up with the focus on its first button makes none.
pub(crate) fn hear_the_focus(
    mut commands: Commands,
    mut menus: Query<(&MenuState, &mut HeardFocus)>,
) {
    for (state, mut heard) in &mut menus {
        let now = state.is_active().then(|| state.focused()).flatten();
        if heard.0 == now {
            continue;
        }
        if heard.0.is_some() && now.is_some() {
            sound::play(&mut commands, Effect::MenuMove);
        }
        heard.0 = now;
    }
}
