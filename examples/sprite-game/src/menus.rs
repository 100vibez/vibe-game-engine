//! The title screen, the pause menu and the message after the last star: menus of the engine
//! (`vibe_engine::ui`), with the look of [`crate::pixel_look`].
//!
//! The engine moves the focus with the arrows and Tab, presses with Enter, Space or the
//! mouse, and Escape presses Resume. The menus are not modal: they take only the keys that
//! they use, so the game sees W and S and moves the focus with them too
//! (`focus_with_w_and_s`): the engine has no group of systems yet in which a game's menu input
//! could run before its own (issue #947). While a menu is shown, the systems of the character
//! do nothing. The game shows the menus of its [`Mode`], acts on the pressed buttons and plays
//! a sound when the focus moves and when a button is pressed.

use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;

use crate::mode::{new_round, Fresh, Mode, Round};
use crate::pixel_look::{Look, Placed};
use crate::sound::{self, Effect};
use crate::stars::Score;

/// The names of the buttons, which [`MenuPressed`] gives.
pub const START: &str = "start";
pub const QUIT: &str = "quit";
pub const RESUME: &str = "resume";
pub const RESTART: &str = "restart";
pub const TO_TITLE: &str = "title";

/// The name of the game, on the title screen.
pub const TITLE: &str = "FALLEN STARS";

/// The line of help under the title menu.
pub const HELP: &str = "ARROWS OR WASD: WALK    ESC: PAUSE";

/// The menu of the title screen: the name of the game, Start and Quit.
#[derive(Debug)]
pub struct TitleScreen;
component!(TitleScreen);

/// The line of help under the title menu.
#[derive(Debug)]
pub struct HelpLine;
component!(HelpLine);

/// The pause menu.
#[derive(Debug)]
pub struct PauseMenu;
component!(PauseMenu);

/// The message after the last star.
#[derive(Debug)]
pub struct FoundMessage;
component!(FoundMessage);

/// The button that had the focus in the last frame, to hear when the focus moves: the engine
/// sends no event for it (issue #947).
#[derive(Debug, Default)]
pub struct HeardFocus(Option<usize>);
component!(HeardFocus);

/// Set when the player pressed Quit on the title screen. [`crate::EndOnQuit`] ends the
/// program then: the engine has no way yet for a game to close its window (issue #945).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuitAsked(pub bool);
resource!(QuitAsked);

/// The mode in which a menu is shown.
#[derive(Clone, Copy, Debug)]
pub struct ShownIn(pub Mode);
component!(ShownIn);

/// Puts the menus into the world, each shown in its mode. Each has a panel that hides the
/// meadow behind it, so nothing of the meadow crosses a button or a letter.
pub(crate) fn spawn_menus(mut commands: Commands) {
    let placed = |look, y| Placed {
        look,
        offset: [0.0, y],
    };
    let title = Menu::new()
        .label(TITLE)
        .button(START, "START")
        .button(QUIT, "QUIT")
        .with_modal(false);
    let shown = ShownIn(Mode::Title);
    let heard = HeardFocus::default();
    commands.spawn((TitleScreen, shown, placed(Look::Title, -12.0), title, heard));
    let help = Menu::new().label(HELP);
    commands.spawn((HelpLine, shown, placed(Look::Help, 78.0), help));
    // The engine draws no menu without an item: an empty label.
    let dim = Menu::new().label("").with_visible(false);
    commands.spawn((ShownIn(Mode::Paused), placed(Look::Dim, 0.0), dim));
    let pause = Menu::new()
        .label("PAUSED")
        .button(RESUME, "RESUME")
        .button(RESTART, "RESTART")
        .button(TO_TITLE, "QUIT TO TITLE")
        .with_back(RESUME)
        .with_modal(false)
        .with_order(1)
        .with_visible(false);
    let shown = ShownIn(Mode::Paused);
    let heard = HeardFocus::default();
    commands.spawn((PauseMenu, shown, placed(Look::Panel, 0.0), pause, heard));
    let found = Menu::new().label(found_text(0.0)).with_visible(false);
    let shown = ShownIn(Mode::AllFound);
    commands.spawn((FoundMessage, shown, placed(Look::Message, 46.0), found));
}

/// The message after the last star, with the time of the round.
#[must_use]
pub fn found_text(seconds: f32) -> String {
    format!("ALL STARS FOUND!\nTIME {seconds:.1}")
}

/// Shows the menus of the mode, and hides the others. The message after the last star shows
/// the time of the round.
pub(crate) fn show_menus(
    mode: Res<Mode>,
    round: Res<Round>,
    mut menus: Query<(&ShownIn, &mut Menu, Option<&FoundMessage>)>,
) {
    for (shown, mut menu, found) in &mut menus {
        let wanted = shown.0 == *mode;
        if menu.visible != wanted {
            menu.visible = wanted;
        }
        if !(wanted && found.is_some()) {
            continue;
        }
        let text = found_text(round.played);
        if menu.items.first().map(|item| item.text()) != Some(text.as_str()) {
            menu.items = Menu::new().label(text).items;
        }
    }
}

/// Acts on a pressed button: starts, goes on, starts again, goes to the title or asks to end
/// the program. Each press plays a sound. Start, Restart and the way to the title begin a new
/// round.
pub(crate) fn act_on_buttons(
    mut pressed: EventReader<MenuPressed>,
    (mut mode, mut quit, mut score): (ResMut<Mode>, ResMut<QuitAsked>, ResMut<Score>),
    mut commands: Commands,
    mut fresh: Fresh<'_, '_>,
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
        new_round(&mut commands, &mut score, &mut fresh);
        *mode = next;
    }
}

/// Esc in the meadow pauses the game. In the pause menu, the engine gives Esc to the menu,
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
