//! What a menu tells the game besides a pressed button, and what a game asks of the menu in
//! front (REQ-UI-009).

use vibe_core::ecs::Entity;

/// The focus of a menu moved from one button to another, by the player.
///
/// The engine sends it once in the frame in which the focus moved, from the system of the
/// group [`MenuInput`](super::MenuInput), so a system of the phase `Update` reads it in the
/// same frame. It sends none when the focus stays where it was, also when the cursor moves
/// over the button that has it, and none when the engine puts the focus on the first button
/// because the menu starts to take the input, or when the game gives the focus with
/// [`MenuState::focus`](super::MenuState::focus).
///
/// ```
/// use vibe_engine::ecs::EventReader;
/// use vibe_engine::ui::MenuFocusMoved;
///
/// fn tick_on_move(mut moved: EventReader<MenuFocusMoved>) {
///     for _ in moved.read() {
///         // play a short sound
///     }
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuFocusMoved {
    /// The entity of the menu.
    pub menu: Entity,
    /// The number of the item that had the focus, from the top: a button.
    pub from: usize,
    /// The number of the item that has the focus now: a button.
    pub to: usize,
    /// What moved it.
    pub by: MenuInputFrom,
}
vibe_core::event!(MenuFocusMoved);

/// What moved the focus of a menu or pressed a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuInputFrom {
    /// The keys of the engine: the arrows, Tab, Enter, Space and Escape.
    Keyboard,
    /// The mouse: the cursor moved over a button, or clicked it.
    Mouse,
    /// A [`MenuCommand`] of the game, such as from its own keys.
    Game,
}

/// A move that a game asks of the menu in front, from its own keys or another device.
///
/// The menu in front does it as it does the keys of the engine, in the same frame when the
/// game sends it from a system of the group [`MenuControls`](super::MenuControls), and in the
/// next frame when it sends it later. A menu that does not take the input ignores it, and so
/// does the frame without a menu in front. Two commands of one kind in a frame count once, as
/// a key does.
///
/// ```
/// use vibe_engine::ecs::{EventWriter, Res};
/// use vibe_engine::input::{KeyCode, Keyboard};
/// use vibe_engine::ui::MenuCommand;
///
/// fn w_and_s_move_the_focus(keyboard: Res<Keyboard>, mut menus: EventWriter<MenuCommand>) {
///     if keyboard.just_pressed(KeyCode::W) {
///         menus.send(MenuCommand::Previous);
///     }
///     if keyboard.just_pressed(KeyCode::S) {
///         menus.send(MenuCommand::Next);
///     }
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuCommand {
    /// The focus goes to the button before, as with arrow up.
    Previous,
    /// The focus goes to the next button, as with arrow down.
    Next,
    /// The button with the focus is pressed, as with Enter.
    Press,
    /// The button that [`Menu::back`](super::Menu::back) names is pressed, as with Escape.
    Back,
}
vibe_core::event!(MenuCommand);
