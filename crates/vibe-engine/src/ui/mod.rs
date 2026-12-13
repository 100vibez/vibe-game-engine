//! Menus of a game: buttons and labels on the screen, with the mouse and the keyboard
//! (`docs/decisions/ADR-0029-game-ui.md`, REQ-UI-001 to REQ-UI-007).
//!
//! A game spawns an entity with a [`Menu`], from a system or in a scene, and reads
//! [`MenuPressed`] to learn which button was pressed:
//!
//! ```
//! use vibe_engine::ecs::{Commands, EventReader};
//! use vibe_engine::ui::{Menu, MenuPressed};
//!
//! fn show_main_menu(mut commands: Commands) {
//!     let menu = Menu::new()
//!         .label("Vibe Puzzle")
//!         .button("start", "Start")
//!         .button("quit", "Quit");
//!     commands.spawn(menu);
//! }
//!
//! fn on_pressed(mut pressed: EventReader<MenuPressed>) {
//!     for event in pressed.read() {
//!         match event.button.as_str() {
//!             "start" => { /* load the first level */ }
//!             "quit" => { /* end the program */ }
//!             _ => {}
//!         }
//!     }
//! }
//! ```
//!
//! The engine lays the menu out, draws it over the finished picture and moves the focus. A
//! text on the screen that changes in every frame, such as a score or a prompt, is a
//! [`TextOnScreen`](vibe_renderer::TextOnScreen), or a `Menu` with labels only when it needs a
//! panel behind it.

mod input;
mod layout;
mod look;
mod menu;
mod react;
#[cfg(test)]
mod tests;

use vibe_core::ecs::SystemOrder;
use vibe_core::{App, Phase, Plugin, WindowInput};

pub use layout::{MenuLayout, Rect, ScreenArea};
pub use look::{BoxLook, MenuLook};
pub use menu::{Menu, MenuItem, MenuPressed, MenuState};

/// Whether a menu that takes input is shown, so that the cursor has to be free and seen.
///
/// The engine writes it in the phase `Input`, only when it changes. While it is true, a game
/// that holds the cursor for a camera gives it back, and it takes the cursor again when the
/// menu is gone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuWantsCursor(pub bool);
vibe_core::resource!(MenuWantsCursor);

/// The system of the engine that gives the input of a frame to the menus, in the phase
/// `Input` after [`WindowInput`]. A system of that phase that reads the keyboard or the mouse
/// after the menus took what they use states that it runs `.after(MenuInput)`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct MenuInput;
vibe_core::system_group!(MenuInput);

/// Adds menus to an app: the event [`MenuPressed`], the resource [`MenuWantsCursor`], and the
/// system of the phase `Input` that gives the input to the menu in front, after the systems
/// that write the keyboard and the mouse ([`MenuInput`]).
///
/// [`DefaultPlugins`](crate::DefaultPlugins) adds it.
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<MenuPressed>();
        app.insert_resource(MenuWantsCursor::default());
        let system = input::take_menu_input.after(WindowInput);
        app.add_system_in(Phase::Input, system.in_group(MenuInput));
    }

    fn name(&self) -> &'static str {
        "UiPlugin"
    }
}
