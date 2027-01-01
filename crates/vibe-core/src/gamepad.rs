//! What a gamepad reports: that it is there, its buttons, its sticks and its triggers
//! (REQ-INPUT-021).

use serde::{Deserialize, Serialize};

/// A button of a gamepad, named by its place, because the letter or the shape that is printed
/// on it differs from maker to maker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GamepadButton {
    /// The lowest of the four buttons under the right thumb.
    South,
    /// The right one of the four.
    East,
    /// The left one of the four.
    West,
    /// The highest of the four.
    North,
    /// The upper button at the front on the left, over the trigger.
    LeftShoulder,
    /// The upper button at the front on the right, over the trigger.
    RightShoulder,
    /// The small button left of the middle.
    Select,
    /// The small button right of the middle, which pauses most games.
    Start,
    /// The button in the middle with the sign of the maker. The system often keeps it.
    Guide,
    /// The left stick, pushed in.
    LeftStick,
    /// The right stick, pushed in.
    RightStick,
    /// Up on the cross.
    DPadUp,
    /// Down on the cross.
    DPadDown,
    /// Left on the cross.
    DPadLeft,
    /// Right on the cross.
    DPadRight,
}

impl GamepadButton {
    /// Every button.
    pub const ALL: [Self; 15] = [
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::Select,
        Self::Start,
        Self::Guide,
        Self::LeftStick,
        Self::RightStick,
        Self::DPadUp,
        Self::DPadDown,
        Self::DPadLeft,
        Self::DPadRight,
    ];
}

/// Something of a gamepad that moves by degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GamepadAxis {
    /// The left stick, from -1 at the left to 1 at the right.
    LeftStickX,
    /// The left stick, from -1 at the bottom to 1 at the top.
    LeftStickY,
    /// The right stick, from -1 at the left to 1 at the right.
    RightStickX,
    /// The right stick, from -1 at the bottom to 1 at the top.
    RightStickY,
    /// The left trigger, from 0 to 1 when it is pulled through.
    LeftTrigger,
    /// The right trigger, from 0 to 1 when it is pulled through.
    RightTrigger,
}

impl GamepadAxis {
    /// Every axis.
    pub const ALL: [Self; 6] = [
        Self::LeftStickX,
        Self::LeftStickY,
        Self::RightStickX,
        Self::RightStickY,
        Self::LeftTrigger,
        Self::RightTrigger,
    ];
}

/// What happened to a gamepad.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum GamepadChange {
    /// It is there: it was plugged in, or it was there when the game started. It can be said
    /// again of one that is known already.
    Connected,
    /// It is gone.
    Removed,
    /// A button went down or up.
    Button {
        /// The button.
        button: GamepadButton,
        /// Down when true.
        pressed: bool,
    },
    /// A stick or a trigger has a new value, as the device gave it, without a dead zone.
    Axis {
        /// The stick and its direction, or the trigger.
        axis: GamepadAxis,
        /// From -1 to 1 for a stick, from 0 to 1 for a trigger.
        value: f32,
    },
    /// Where a stick or a trigger stands, said when it is asked for and not because somebody
    /// moved it: at the start, when the window has the focus again, around a recording.
    Stands {
        /// The stick and its direction, or the trigger.
        axis: GamepadAxis,
        /// As for [`Self::Axis`].
        value: f32,
    },
    /// Nothing of it is held any more, and no button tells that it went up: at a load of a
    /// recording.
    LetGo,
}
