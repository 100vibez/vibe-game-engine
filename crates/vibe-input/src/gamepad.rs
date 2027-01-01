//! The state of the gamepads (REQ-INPUT-021, REQ-INPUT-022).

use std::collections::{BTreeMap, HashMap, HashSet};

use vibe_core::{GamepadAxis, GamepadButton, GamepadChange, WindowReport};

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

impl DeadZone {
    /// Each part from 0 to 1. One that is no number is the default.
    fn valid(self) -> Self {
        let part = |value: f32, default: f32| {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                default
            }
        };
        let default = Self::default();
        Self {
            stick: part(self.stick, default.stick),
            trigger: part(self.trigger, default.trigger),
        }
    }
}

/// Whether a change says something. A value that is no number does not.
pub(crate) fn is_valid(change: &GamepadChange) -> bool {
    match change {
        GamepadChange::Axis { value, .. } | GamepadChange::Stands { value, .. } => {
            value.is_finite()
        }
        _ => true,
    }
}

/// What is wrong with a report of a gamepad that has a value that is no number. `None` for
/// every other report.
pub(crate) fn wrong(report: &WindowReport) -> Option<String> {
    let WindowReport::Gamepad { pad, change } = report else {
        return None;
    };
    (!is_valid(change)).then(|| {
        format!("the value of a stick or a trigger of gamepad {pad} is not finite: {change:?}")
    })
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
    /// The buttons of the device that are down, before the corrections.
    held: HashSet<GamepadButton>,
    buttons: HashMap<GamepadButton, KeyState>,
    axes: HashMap<GamepadAxis, f32>,
    dead: DeadZone,
    /// Something else has it for the rest of the frame.
    is_taken: bool,
}

impl Gamepad {
    fn new(id: u32, dead: DeadZone) -> Self {
        Self {
            id,
            held: HashSet::new(),
            buttons: HashMap::new(),
            axes: HashMap::new(),
            dead,
            is_taken: false,
        }
    }

    /// Its number, the same for as long as it is connected.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.id
    }

    fn state(&self, button: GamepadButton) -> KeyState {
        let state = self.buttons.get(&button).filter(|_| !self.is_taken);
        state.copied().unwrap_or_default()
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
        let value = self.axes.get(&axis).filter(|_| !self.is_taken);
        value.copied().unwrap_or(0.0)
    }

    /// Notes a button of the device. Returns whether it is a new press.
    fn press(&mut self, button: GamepadButton, pressed: bool, layout: &GamepadLayout) -> bool {
        let is_new = pressed && self.held.insert(button);
        if !pressed {
            self.held.remove(&button);
        }
        // Another button of the device can count as the same one of the game.
        let button = layout.button(button);
        let is_down = self.held.iter().any(|&held| layout.button(held) == button);
        self.put(button, is_down);
        is_new
    }

    /// Puts a button of the game down or up.
    fn put(&mut self, button: GamepadButton, pressed: bool) {
        let state = self.buttons.entry(button).or_default();
        if pressed != state.pressed {
            state.pressed = pressed;
            state.just_pressed |= pressed;
            state.just_released |= !pressed;
        }
    }

    /// Returns whether the stick or the trigger moved, and stands outside its dead zone.
    fn set(&mut self, axis: GamepadAxis, value: f32) -> bool {
        let least = match axis {
            GamepadAxis::LeftTrigger | GamepadAxis::RightTrigger => 0.0,
            _ => -1.0,
        };
        let value = value.clamp(least, 1.0);
        let before = self.raw(axis);
        self.axes.insert(axis, value);
        value != before && self.is_moved(axis)
    }

    /// Lets go of everything, without a button that tells it.
    fn let_go(&mut self) {
        self.held.clear();
        self.buttons.clear();
        self.axes.clear();
    }

    /// Whether a stick or a trigger stands outside its dead zone.
    fn is_held(&self) -> bool {
        GamepadAxis::ALL.into_iter().any(|axis| self.is_moved(axis))
    }

    /// Whether the stick or the trigger of the axis stands outside its dead zone.
    fn is_moved(&self, axis: GamepadAxis) -> bool {
        match axis {
            GamepadAxis::LeftStickX | GamepadAxis::LeftStickY => {
                self.stick(Stick::Left) != (0.0, 0.0)
            }
            GamepadAxis::RightStickX | GamepadAxis::RightStickY => {
                self.stick(Stick::Right) != (0.0, 0.0)
            }
            GamepadAxis::LeftTrigger => self.left_trigger() > 0.0,
            GamepadAxis::RightTrigger => self.right_trigger() > 0.0,
        }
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
    /// The reader has said what is connected and how its sticks and triggers stand. Not yet
    /// at the start: it hears nothing of a gamepad that was there before.
    told: bool,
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

    /// The gamepad for a game with one player: the one that was used last. Used is a button
    /// that is pressed anew, and a stick or a trigger that moves outside its dead zone. While
    /// none was, it is the first one with a stick or a trigger that is held there, or else the
    /// first one.
    #[must_use]
    pub fn in_hand(&self) -> Option<&Gamepad> {
        let used = self.in_hand.and_then(|id| self.pads.get(&id));
        used.or_else(|| self.pads.values().find(|pad| pad.is_held()))
            .or_else(|| self.pads.values().next())
    }

    /// The dead zone of every gamepad.
    #[must_use]
    pub fn dead_zone(&self) -> DeadZone {
        self.dead
    }

    /// Sets the dead zone of every gamepad, also of those that are connected later. Each part
    /// is held between 0 and 1, and one that is no number is the default.
    pub fn set_dead_zone(&mut self, dead: DeadZone) {
        let dead = dead.valid();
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
            for (id, change) in self.releases() {
                self.process(id, change);
            }
            self.layout = layout;
            self.ask();
        }
    }

    /// Notes what happened to a gamepad. One that was not known is connected by it. A value
    /// that is no number changes nothing.
    pub fn process(&mut self, id: u32, change: GamepadChange) {
        if !is_valid(&change) {
            return;
        }
        if change == GamepadChange::Removed {
            self.pads.remove(&id);
            self.in_hand = self.in_hand.filter(|&in_hand| in_hand != id);
            return;
        }
        let (dead, layout) = (self.dead, &self.layout);
        let pad = self
            .pads
            .entry(id)
            .or_insert_with(|| Gamepad::new(id, dead));
        let is_used = match change {
            GamepadChange::Button { button, pressed } => pad.press(button, pressed, layout),
            GamepadChange::Axis { axis, value } => pad.set(axis, layout.value(axis, value)),
            // It may be held, but nobody took it up now.
            GamepadChange::Stands { axis, value } => {
                pad.set(axis, layout.value(axis, value));
                false
            }
            GamepadChange::LetGo => {
                pad.let_go();
                false
            }
            GamepadChange::Connected | GamepadChange::Removed => false,
        };
        if is_used {
            self.in_hand = Some(id);
        }
    }

    /// What lets go of every button, and of every stick and trigger. The buttons are those of
    /// the device, since two of them can count as one of the game.
    pub(crate) fn releases(&self) -> Vec<(u32, GamepadChange)> {
        let mut all = Vec::new();
        for (&id, pad) in &self.pads {
            let held = GamepadButton::ALL.into_iter();
            let held = held.filter(|button| pad.held.contains(button));
            all.extend(held.map(|button| {
                let pressed = false;
                (id, GamepadChange::Button { button, pressed })
            }));
            let moved = GamepadAxis::ALL.into_iter();
            let moved = moved.filter(|axis| pad.axes.get(axis).is_some_and(|value| *value != 0.0));
            all.extend(moved.map(|axis| (id, GamepadChange::Stands { axis, value: 0.0 })));
        }
        all
    }

    /// Which gamepads there are and how their sticks and triggers stand, as the device says it.
    pub(crate) fn standing(&self) -> Vec<(u32, GamepadChange)> {
        let mut all = Vec::new();
        for (&id, pad) in &self.pads {
            all.push((id, GamepadChange::Connected));
            all.extend(GamepadAxis::ALL.into_iter().filter_map(|axis| {
                // A direction that is turned round twice is the one of the device.
                let value = self.layout.value(axis, *pad.axes.get(&axis)?);
                Some((id, GamepadChange::Stands { axis, value }))
            }));
        }
        all
    }

    /// Lets go of everything, without telling the game of a button that goes up.
    pub(crate) fn clear(&mut self) {
        self.pads.values_mut().for_each(Gamepad::let_go);
    }

    /// Takes every gamepad for the rest of this frame: for the systems that run after, no
    /// button is down and no stick or trigger moved. They are back in the next frame.
    pub fn take_all(&mut self) {
        for pad in self.pads.values_mut() {
            pad.is_taken = true;
        }
    }

    /// Has the reader say again which gamepads there are and how their sticks and triggers
    /// stand, without letting go of anything.
    pub(crate) fn ask(&mut self) {
        self.told = false;
    }

    /// Forgets the gamepads, until the reader has said again which there are.
    pub(crate) fn forget(&mut self) {
        self.pads.clear();
        self.in_hand = None;
        self.told = false;
    }

    /// Forgets what held for one frame only.
    pub(crate) fn start_frame(&mut self) {
        for pad in self.pads.values_mut() {
            pad.is_taken = false;
            for state in pad.buttons.values_mut() {
                state.just_pressed = false;
                state.just_released = false;
            }
        }
    }

    /// Whether the reader has to say everything again, once.
    // Nothing reads a gamepad in a browser yet (ADR-0238), or without the feature.
    #[cfg(all(feature = "gamepad", not(target_arch = "wasm32")))]
    pub(crate) fn take_ask(&mut self) -> bool {
        !std::mem::replace(&mut self.told, true)
    }
}
