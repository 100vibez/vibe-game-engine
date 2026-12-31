//! The state of the gamepads (REQ-INPUT-021, REQ-INPUT-022).

use std::collections::{BTreeMap, HashMap};

use vibe_core::{GamepadAxis, GamepadButton, GamepadChange, InputSource};

use crate::{GamepadLayout, KeyState};

/// One of the two sticks of a gamepad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stick {
    /// Under the left thumb.
    Left,
    /// Under the right thumb.
    Right,
}

/// How far a stick or a trigger is moved before it counts, as a part of its whole way.
///
/// A stick that nobody touches does not stand exactly in its middle, and a car would pull to
/// one side by it. The value grows from 0 at the end of the dead zone, without a step, to 1 at
/// the end of the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadZone {
    /// For a stick, in every direction from its middle.
    pub stick: f32,
    /// For a trigger, from where it is let go.
    pub trigger: f32,
}

impl Default for DeadZone {
    /// 0.15 of the way of a stick, 0.05 of a trigger.
    fn default() -> Self {
        Self {
            stick: 0.15,
            trigger: 0.05,
        }
    }
}

/// `value`, from 0 to 1, without the part of the way that does not count. A dead zone as wide
/// as the way leaves nothing.
fn past(dead: f32, value: f32) -> f32 {
    if value <= dead || dead >= 1.0 {
        return 0.0;
    }
    ((value - dead) / (1.0 - dead)).min(1.0)
}

/// One gamepad that is connected.
#[derive(Debug, Clone)]
pub struct Gamepad {
    id: u32,
    buttons: HashMap<GamepadButton, KeyState>,
    axes: HashMap<GamepadAxis, f32>,
    dead: DeadZone,
}

impl Gamepad {
    fn new(id: u32, dead: DeadZone) -> Self {
        Self {
            id,
            buttons: HashMap::new(),
            axes: HashMap::new(),
            dead,
        }
    }

    /// Its number, the same for as long as it is connected.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.id
    }

    fn state(&self, button: GamepadButton) -> KeyState {
        self.buttons.get(&button).copied().unwrap_or_default()
    }

    /// Whether a button is down.
    #[must_use]
    pub fn pressed(&self, button: GamepadButton) -> bool {
        self.state(button).pressed
    }

    /// Whether a button went down in this frame. It may be up again already.
    #[must_use]
    pub fn just_pressed(&self, button: GamepadButton) -> bool {
        self.state(button).just_pressed
    }

    /// Whether a button went up in this frame. It may be down again already.
    #[must_use]
    pub fn just_released(&self, button: GamepadButton) -> bool {
        self.state(button).just_released
    }

    /// The buttons that are down, in the order of their names in [`GamepadButton`].
    pub fn down(&self) -> impl Iterator<Item = GamepadButton> + '_ {
        let all = GamepadButton::ALL.into_iter();
        all.filter(|button| self.pressed(*button))
    }

    /// Where a stick stands, x to the right and y up, each from -1 to 1: (0, 0) within the
    /// dead zone, and never longer than 1.
    #[must_use]
    pub fn stick(&self, stick: Stick) -> (f32, f32) {
        let (x, y) = match stick {
            Stick::Left => (GamepadAxis::LeftStickX, GamepadAxis::LeftStickY),
            Stick::Right => (GamepadAxis::RightStickX, GamepadAxis::RightStickY),
        };
        let (x, y) = (self.raw(x), self.raw(y));
        let length = x.hypot(y);
        let counts = past(self.dead.stick, length);
        if counts == 0.0 {
            return (0.0, 0.0);
        }
        (x / length * counts, y / length * counts)
    }

    /// How far the left trigger is pulled, from 0 to 1: 0 within the dead zone.
    #[must_use]
    pub fn left_trigger(&self) -> f32 {
        past(self.dead.trigger, self.raw(GamepadAxis::LeftTrigger))
    }

    /// How far the right trigger is pulled, from 0 to 1: 0 within the dead zone.
    #[must_use]
    pub fn right_trigger(&self) -> f32 {
        past(self.dead.trigger, self.raw(GamepadAxis::RightTrigger))
    }

    /// The value of an axis without a dead zone, as the device gave it, or turned round where
    /// the [`GamepadLayout`] says so.
    #[must_use]
    pub fn raw(&self, axis: GamepadAxis) -> f32 {
        self.axes.get(&axis).copied().unwrap_or(0.0)
    }

    fn press(&mut self, button: GamepadButton, pressed: bool) {
        let state = self.buttons.entry(button).or_default();
        if pressed != state.pressed {
            state.pressed = pressed;
            state.just_pressed |= pressed;
            state.just_released |= !pressed;
        }
    }

    fn set(&mut self, axis: GamepadAxis, value: f32) {
        let least = match axis {
            GamepadAxis::LeftTrigger | GamepadAxis::RightTrigger => 0.0,
            _ => -1.0,
        };
        if value.is_finite() {
            self.axes.insert(axis, value.clamp(least, 1.0));
        }
    }

    /// Whether somebody has a hand on it.
    fn is_used(&self) -> bool {
        self.buttons.values().any(|state| state.pressed)
            || [Stick::Left, Stick::Right].map(|stick| self.stick(stick)) != [(0.0, 0.0); 2]
            || self.left_trigger() > 0.0
            || self.right_trigger() > 0.0
    }
}

/// The gamepads that are connected, as a resource.
///
/// [`InputPlugin`](crate::InputPlugin) adds it, with the system that writes it in each frame.
/// Only a game with a window reads the gamepads of the machine. A test sends reports by hand:
///
/// ```
/// use vibe_core::{App, GamepadAxis, GamepadChange, WindowReport};
/// use vibe_input::{Gamepads, InputPlugin};
///
/// let mut app = App::new();
/// app.add_plugin(InputPlugin);
/// let change = GamepadChange::Axis { axis: GamepadAxis::RightTrigger, value: 1.0 };
/// app.world_mut().send_event(WindowReport::Gamepad { pad: 0, change });
/// app.update();
///
/// let pads = app.world().resource::<Gamepads>();
/// assert_eq!(pads.in_hand().map(|pad| pad.right_trigger()), Some(1.0));
/// ```
#[derive(Debug, Default)]
pub struct Gamepads {
    pads: BTreeMap<u32, Gamepad>,
    dead: DeadZone,
    layout: GamepadLayout,
    in_hand: Option<u32>,
    source: InputSource,
    /// The reader has to say again what is connected and how its sticks and triggers stand.
    ask: bool,
}
vibe_core::resource!(Gamepads);

impl Gamepads {
    /// The gamepads that are connected, in the order of their numbers.
    pub fn iter(&self) -> impl Iterator<Item = &Gamepad> {
        self.pads.values()
    }

    /// The gamepad with a number, while it is connected.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&Gamepad> {
        self.pads.get(&id)
    }

    /// Whether no gamepad is connected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pads.is_empty()
    }

    /// The gamepad for a game with one player: the one that was used last, or the first one
    /// while none was.
    #[must_use]
    pub fn in_hand(&self) -> Option<&Gamepad> {
        let used = self.in_hand.and_then(|id| self.pads.get(&id));
        used.or_else(|| self.pads.values().next())
    }

    /// The dead zone of every gamepad.
    #[must_use]
    pub fn dead_zone(&self) -> DeadZone {
        self.dead
    }

    /// Sets the dead zone of every gamepad, also of those that are connected later.
    pub fn set_dead_zone(&mut self, dead: DeadZone) {
        self.dead = dead;
        for pad in self.pads.values_mut() {
            pad.dead = dead;
        }
    }

    /// The corrections of the buttons and axes.
    #[must_use]
    pub fn layout(&self) -> &GamepadLayout {
        &self.layout
    }

    /// Sets the corrections of the buttons and axes of every gamepad. What is held is let go,
    /// since it may be another button from now on.
    pub fn set_layout(&mut self, layout: GamepadLayout) {
        if self.layout != layout {
            self.let_go();
            self.layout = layout;
        }
    }

    /// Notes what happened to a gamepad. One that was not known is connected by it.
    pub fn process(&mut self, id: u32, change: GamepadChange) {
        if change == GamepadChange::Removed {
            self.pads.remove(&id);
            return;
        }
        let change = self.layout.correct(change);
        let dead = self.dead;
        let pad = self
            .pads
            .entry(id)
            .or_insert_with(|| Gamepad::new(id, dead));
        match change {
            GamepadChange::Button { button, pressed } => pad.press(button, pressed),
            GamepadChange::Axis { axis, value } => pad.set(axis, value),
            GamepadChange::Connected | GamepadChange::Removed => {}
        }
        if pad.is_used() {
            self.in_hand = Some(id);
        }
    }

    /// Releases every button, and every stick and trigger, as when the window loses the focus.
    /// A stick that is still held counts again when the window has the focus, a button when it
    /// is pressed anew.
    pub fn let_go(&mut self) {
        for pad in self.pads.values_mut() {
            let down: Vec<GamepadButton> = pad.buttons.keys().copied().collect();
            for button in down {
                pad.press(button, false);
            }
            pad.axes.clear();
        }
        self.ask = true;
    }

    /// Forgets what held for one frame only. When a recording starts or ends, forgets the
    /// gamepads too: those of the recording are not those of the machine.
    pub(crate) fn start_frame(&mut self, source: InputSource) {
        if source != self.source {
            self.source = source;
            self.pads.clear();
            self.in_hand = None;
            self.ask = true;
        }
        for state in self
            .pads
            .values_mut()
            .flat_map(|pad| pad.buttons.values_mut())
        {
            state.just_pressed = false;
            state.just_released = false;
        }
    }

    /// Whether the reader has to say everything again, once.
    // Nothing reads a gamepad in a browser yet (ADR-0238).
    #[cfg_attr(target_arch = "wasm32", expect(dead_code))]
    pub(crate) fn take_ask(&mut self) -> bool {
        std::mem::take(&mut self.ask)
    }
}
