//! The component of a menu, its state and the event of a pressed button (REQ-UI-001,
//! REQ-UI-003).

use serde::{Deserialize, Serialize};
use vibe_core::ecs::Entity;
use vibe_renderer::ScreenPlace;

use super::{MenuInputFrom, MenuLook};

/// A menu on the screen: a column of buttons and labels on a panel.
///
/// The engine lays it out, draws it over the finished picture and moves the focus with the
/// mouse and the keyboard. When a button is pressed, it sends [`MenuPressed`] with the name of
/// the button. A menu without buttons, such as a prompt, only shows its labels.
///
/// ```
/// use vibe_engine::ui::Menu;
///
/// let main_menu = Menu::new()
///     .label("Vibe Puzzle")
///     .button("start", "Start")
///     .button("quit", "Quit");
/// let prompt = Menu::new().label("E: pick up").without_panel();
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menu {
    /// The items, from the top.
    pub items: Vec<MenuItem>,
    /// What the menu looks like.
    pub look: MenuLook,
    /// The place of the screen that the panel is at. The same place of the panel is put
    /// there, as for a text on the screen.
    pub place: ScreenPlace,
    /// How far the panel is moved from its place, to the right and down.
    pub offset: [f32; 2],
    /// Of two menus, the one with the higher order is in front and takes the input. Menus are
    /// in front of every [`TextOnScreen`](vibe_renderer::TextOnScreen).
    pub order: i32,
    /// Whether the menu is shown. A menu that is not shown costs nothing and takes no input.
    pub visible: bool,
    /// The name of the button that Escape presses, if any: "back", "resume" and the like.
    pub back: Option<String>,
    /// Whether the menu takes all keys, mouse buttons, mouse motion and the wheel while it is
    /// shown, so that the game under it acts on none. When false, it takes only what it uses.
    pub modal: bool,
    /// What the place, the offset and the lengths of the look are in: the units of the window,
    /// or the pixels of the fixed view of the game (REQ-UI-008).
    pub units: MenuUnits,
}
vibe_core::component!(Menu);

impl Default for Menu {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            look: MenuLook::default(),
            place: ScreenPlace::Center,
            offset: [0.0; 2],
            order: 0,
            visible: true,
            back: None,
            modal: true,
            units: MenuUnits::Window,
        }
    }
}

/// What the place, the offset and the lengths of the look of a menu are in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuUnits {
    /// The units of the window size: the scale of the display multiplies them (REQ-UI-002).
    #[default]
    Window,
    /// The pixels of the fixed view of the game
    /// ([`Smoothing::FixedView`](vibe_renderer::Smoothing::FixedView)). The menu is laid out in
    /// the view, drawn on whole pixels of it and shown with it, each of its pixels a square of
    /// whole pixels of the window (REQ-UI-008). Without a fixed view, the same as `Window`.
    ViewPixels,
}

/// One row of a menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuItem {
    /// A button.
    Button {
        /// The name that [`MenuPressed`] gives. It does not change with the language.
        name: String,
        /// The text on the button.
        label: String,
    },
    /// A text that does not react, such as a title. `\n` starts a new line.
    Label {
        /// The text.
        text: String,
    },
}

impl MenuItem {
    /// The name of the button, or `None` for a label.
    #[must_use]
    pub fn button_name(&self) -> Option<&str> {
        match self {
            Self::Button { name, .. } => Some(name),
            Self::Label { .. } => None,
        }
    }

    /// The text that is shown.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Button { label, .. } => label,
            Self::Label { text } => text,
        }
    }
}

impl Menu {
    /// A menu with no items, in the centre of the screen, shown, and modal.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same with a button at the end.
    #[must_use]
    pub fn button(mut self, name: impl Into<String>, label: impl Into<String>) -> Self {
        self.items.push(MenuItem::Button {
            name: name.into(),
            label: label.into(),
        });
        self
    }

    /// The same with a label at the end.
    #[must_use]
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.items.push(MenuItem::Label { text: text.into() });
        self
    }

    /// The same with another look.
    #[must_use]
    pub fn with_look(mut self, look: MenuLook) -> Self {
        self.look = look;
        self
    }

    /// The same with no panel behind the items.
    #[must_use]
    pub fn without_panel(mut self) -> Self {
        self.look.panel.color = [0.0; 4];
        self.look.panel.border = 0.0;
        self
    }

    /// The same at a place of the screen, moved by `offset`.
    #[must_use]
    pub fn at(mut self, place: ScreenPlace, offset: [f32; 2]) -> Self {
        self.place = place;
        self.offset = offset;
        self
    }

    /// The same with an order.
    #[must_use]
    pub fn with_order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    /// The same with the button that Escape presses.
    #[must_use]
    pub fn with_back(mut self, name: impl Into<String>) -> Self {
        self.back = Some(name.into());
        self
    }

    /// The same, modal or not. See [`Self::modal`].
    #[must_use]
    pub fn with_modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// The same in other units. See [`Self::units`].
    #[must_use]
    pub fn with_units(mut self, units: MenuUnits) -> Self {
        self.units = units;
        self
    }

    /// The same, shown or not.
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// The number of each item that is a button, from the top.
    pub fn buttons(&self) -> impl Iterator<Item = usize> + '_ {
        let items = self.items.iter().enumerate();
        items.filter_map(|(index, item)| item.button_name().map(|_| index))
    }

    /// The number of the item that is the button with this name.
    #[must_use]
    pub fn button_index(&self, name: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.button_name() == Some(name))
    }

    /// Whether the menu is shown and has a button: it takes input then.
    #[must_use]
    pub fn takes_input(&self) -> bool {
        self.visible && self.buttons().next().is_some()
    }
}

/// Where the focus and the mouse are in a menu. The engine adds it to each entity with a
/// [`Menu`], and writes it only when it changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub(crate) focused: Option<usize>,
    pub(crate) pressed: Option<usize>,
    /// Whether the menu took input in the last frame.
    pub(crate) active: bool,
}
vibe_core::component!(MenuState);

impl MenuState {
    /// The number of the item that has the focus: a button.
    #[must_use]
    pub fn focused(&self) -> Option<usize> {
        self.focused
    }

    /// The number of the button that the mouse holds down.
    #[must_use]
    pub fn pressed(&self) -> Option<usize> {
        self.pressed
    }

    /// Whether the menu takes the input: it is the one in front of those that are shown and
    /// have a button.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Gives the focus to an item. When the item is not a button, the first button gets it.
    ///
    /// A menu that takes the input again starts at its first button, unless the game gave the
    /// focus to another while the menu did not take the input.
    pub fn focus(&mut self, item: usize) {
        self.focused = Some(item);
    }
}

/// A button of a menu was pressed: with the mouse, Enter or Space, Escape for the button
/// that [`Menu::back`] names, or a [`MenuCommand`](super::MenuCommand) of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuPressed {
    /// The entity of the menu.
    pub menu: Entity,
    /// The name of the button.
    pub button: String,
    /// What pressed it.
    pub by: MenuInputFrom,
}
vibe_core::event!(MenuPressed);
