//! The menus of the demo (REQ-DEMO-004): the title with Start and Quit, the pause menu, the
//! loading view and the message of a change that failed (REQ-DEMO-005), all menus of the
//! engine (`vibe_engine::ui`).
//!
//! The engine moves the focus with the arrows and Tab, presses with Enter, Space or a click,
//! and gives the focus to the first button of a menu that appears: Start and Resume. The
//! menus are modal, so the level under them sees no key or button while one is shown, and
//! the engine frees the cursor for them and grabs it again on leaving only if the grab was
//! held. Escape in the pause menu presses Resume; on the title it does nothing.

use vibe_engine::core::{EndRequest, WindowReport};
use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;
use vibe_engine::ui::{MenuInputFrom, MenuItem, MenuLook};

use crate::change::{quit, Destination, SceneChanges, FIRST_LEVEL};
use crate::mode::Mode;
use crate::scroll::ScrollGuard;
use vibe_engine::assets::project::Project;

/// The names of the buttons, which [`MenuPressed`] gives.
pub const START: &str = "start";
/// Ends the game, from every menu.
pub const QUIT: &str = "quit";
/// Continues the run that was paused.
pub const RESUME: &str = "resume";
/// Enters the level being played afresh.
pub const RESTART: &str = "restart";
/// Returns to the title.
pub const MAIN_MENU: &str = "main_menu";
/// Asks again for the change that failed.
pub const RETRY: &str = "retry";

/// The name of the game, on the title.
pub const TITLE: &str = "VIBE DEMO";

/// The line that says how to pause, shown while a level is played: a player without a
/// middle button pauses by scrolling, even with the cursor held.
pub const PAUSE_HINT: &str = "Esc, middle button or scroll down: pause";

/// The menu that a mode shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownIn(pub Mode);
vibe_engine::component!(ShownIn);

/// The view of a pending change, whose label names the destination.
#[derive(Debug)]
pub struct LoadingView;
vibe_engine::component!(LoadingView);

/// The message of a change that failed, whose label names the destination and the reason.
#[derive(Debug)]
pub struct FailureView;
vibe_engine::component!(FailureView);

/// The menu of the title, shown: its name with Start and Quit.
#[must_use]
pub fn title_menu() -> Menu {
    Menu::new()
        .label(TITLE)
        .button(START, "Start")
        .button(QUIT, "Quit")
}

/// The line that says how to pause, hidden: one small line at the bottom of the screen, on a
/// box that is as wide as the line. It takes no input.
#[must_use]
pub fn pause_hint() -> Menu {
    let mut look = MenuLook::default();
    look.label_size = 18.0;
    look.padding = 10.0;
    Menu::new()
        .with_look(look)
        .label(PAUSE_HINT)
        .at(ScreenPlace::Bottom, [0.0, -24.0])
        .with_modal(false)
        .with_visible(false)
}

/// The view of a pending change, hidden: a label that names the destination, and Quit.
#[must_use]
pub fn loading_view() -> Menu {
    Menu::new()
        .label("Loading")
        .button(QUIT, "Quit")
        .with_order(2)
        .with_visible(false)
}

/// The message of a change that failed, hidden: a label that names the destination and the
/// reason, with Retry, Main menu and Quit.
#[must_use]
pub fn failure_view() -> Menu {
    Menu::new()
        .label("")
        .button(RETRY, "Retry")
        .button(MAIN_MENU, "Main menu")
        .button(QUIT, "Quit")
        .with_order(3)
        .with_visible(false)
}

/// What the loading view says about a destination.
#[must_use]
pub fn loading_text(name: &str) -> String {
    format!("Loading {name}")
}

/// What the message of a change that failed says.
#[must_use]
pub fn failure_text(name: &str, reason: &str) -> String {
    format!("Cannot load {name}: {reason}")
}

/// Puts the menus into the world, each hidden until its mode.
pub(crate) fn spawn_menus(mut commands: Commands) {
    commands.spawn((ShownIn(Mode::Title), title_menu().with_visible(false)));
    let pause = Menu::new()
        .label("Paused")
        .button(RESUME, "Resume")
        .button(RESTART, "Restart level")
        .button(MAIN_MENU, "Main menu")
        .button(QUIT, "Quit")
        .with_back(RESUME)
        .with_order(1)
        .with_visible(false);
    commands.spawn((ShownIn(Mode::Paused), pause));
    commands.spawn((ShownIn(Mode::Playing), pause_hint()));
    commands.spawn((ShownIn(Mode::Loading), LoadingView, loading_view()));
    commands.spawn((ShownIn(Mode::Failed), FailureView, failure_view()));
}

/// Shows the menus of the mode and hides the others. The loading view and the failure
/// message name their destination.
pub(crate) fn show_menus(
    mode: Res<Mode>,
    changes: Res<SceneChanges>,
    mut menus: Query<(
        &ShownIn,
        &mut Menu,
        Option<&LoadingView>,
        Option<&FailureView>,
    )>,
) {
    for (shown, mut menu, loading, failed) in menus.iter_mut() {
        let visible = shown.0 == *mode;
        if menu.visible != visible {
            menu.visible = visible;
        }
        let text = match (loading, failed) {
            (Some(_), _) => changes.pending().map(|next| loading_text(&next.name)),
            (_, Some(_)) => changes
                .failure()
                .map(|failure| failure_text(&failure.destination.name, &failure.reason)),
            _ => None,
        };
        if let Some(text) = text {
            set_label(&mut menu, text);
        }
    }
}

fn set_label(menu: &mut Menu, text: String) {
    let Some(MenuItem::Label { text: label }) = menu.items.first_mut() else {
        return;
    };
    if *label != text {
        *label = text;
    }
}

/// Opens the pause menu from a level: Escape, a middle press or scrolling down. Runs before
/// the player reads the actions, so the input that opens it moves nothing.
/// Scrolling after a change of mode is left alone until it stops ([`crate::scroll`]).
pub(crate) fn open_pause(
    (keyboard, mouse): (Res<Keyboard>, Res<Mouse>),
    guard: Res<ScrollGuard>,
    mut mode: ResMut<Mode>,
) {
    if !mode.plays() {
        return;
    }
    let escape = keyboard.just_pressed(KeyCode::Escape);
    let middle = mouse.just_pressed(MouseButton::Middle);
    if escape || middle || guard.scrolled_down() {
        *mode = Mode::Paused;
    }
}

/// What the systems that act on the buttons change.
pub(crate) type Acting<'w> = (
    ResMut<'w, Mode>,
    ResMut<'w, SceneChanges>,
    ResMut<'w, Scenes>,
    ResMut<'w, EndRequest>,
);

/// Acts on the pressed buttons. A click that the loss of the focus ended is not a press: the
/// window reports the button up when it loses the focus, and that release is ignored.
pub(crate) fn act_on_buttons(
    mut pressed: EventReader<MenuPressed>,
    mut reports: EventReader<WindowReport>,
    project: OptionalRes<Project>,
    (mut mode, mut changes, mut scenes, mut end): Acting,
) {
    let focus_lost = reports
        .read()
        .any(|report| *report == WindowReport::Focused(false));
    let presses: Vec<MenuPressed> = pressed.read().cloned().collect();
    for press in presses {
        if focus_lost && press.by == MenuInputFrom::Mouse {
            continue;
        }
        let at = *mode;
        let project = project.get();
        match (at, press.button.as_str()) {
            (_, QUIT) => quit(&mut changes, &mut scenes, &mut end),
            (Mode::Title, START) => {
                let first = Destination::of_key(project, FIRST_LEVEL);
                changes.request(first, &mut scenes, &mut mode);
            }
            (Mode::Paused, RESUME) => *mode = Mode::Playing,
            (Mode::Paused, RESTART) => {
                changes.restart(&mut scenes, &mut mode);
            }
            (Mode::Paused | Mode::Failed | Mode::Ending, MAIN_MENU) => {
                let menu = Destination::title(project);
                changes.request(menu, &mut scenes, &mut mode);
            }
            (Mode::Failed, RETRY) => {
                let failed = changes.failure().map(|failure| failure.destination.clone());
                if let Some(destination) = failed {
                    changes.request(destination, &mut scenes, &mut mode);
                }
            }
            _ => {}
        }
    }
}
