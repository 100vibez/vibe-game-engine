//! What a game changes about the buttons and axes of a gamepad that reports them wrongly
//! (REQ-INPUT-023).

use serde::{Deserialize, Serialize};
use vibe_core::{GamepadAxis, GamepadButton, GamepadChange};

/// Corrections for gamepads that the table of the library does not know or has wrong: buttons
/// that lie elsewhere, and sticks that read the wrong way round.
///
/// It is data, so that a game can keep it with the settings of the player. Without an entry
/// everything is as the device reports it.
///
/// ```
/// use vibe_core::{GamepadAxis, GamepadButton};
/// use vibe_input::{GamepadLayout, Gamepads};
///
/// let mut pads = Gamepads::default();
/// pads.set_layout(GamepadLayout {
///     buttons: vec![
///         (GamepadButton::South, GamepadButton::East),
///         (GamepadButton::East, GamepadButton::South),
///     ],
///     turned: vec![GamepadAxis::LeftStickY],
/// });
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadLayout {
    /// The button that is reported, and the one that it is. The first entry of a button counts.
    pub buttons: Vec<(GamepadButton, GamepadButton)>,
    /// The directions of a stick that read the wrong way round. A trigger has only one
    /// direction, and is left as it is.
    pub turned: Vec<GamepadAxis>,
}

impl GamepadLayout {
    /// What a report means with the corrections.
    pub(crate) fn correct(&self, change: GamepadChange) -> GamepadChange {
        match change {
            GamepadChange::Button { button, pressed } => {
                let entry = self.buttons.iter().find(|entry| entry.0 == button);
                let button = entry.map_or(button, |entry| entry.1);
                GamepadChange::Button { button, pressed }
            }
            GamepadChange::Axis { axis, value } if self.turns(axis) => GamepadChange::Axis {
                axis,
                value: -value,
            },
            change => change,
        }
    }

    fn turns(&self, axis: GamepadAxis) -> bool {
        let is_trigger = matches!(axis, GamepadAxis::LeftTrigger | GamepadAxis::RightTrigger);
        !is_trigger && self.turned.contains(&axis)
    }
}
