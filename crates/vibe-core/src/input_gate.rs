//! What of the input of the window reaches the game: the keys only while the window has the
//! focus, and the motion of the mouse only while the window also holds the cursor
//! (REQ-INPUT-018). A game that the editor plays in its Viewport gets its input through the
//! same gate (REQ-INPUT-019).

use crate::{CursorGrab, GamepadChange, World};
use crate::{InputSource, WindowReport};

/// Follows the focus of the window, and lets through the input that the game may read.
///
/// The system sends the motion of the mouse (`DeviceEvent::MouseMotion`) to a program
/// whatever window the cursor is over and whichever window has the focus. Handed over as it
/// came, a mouse moved over another window turned the camera of a game. So the motion counts
/// only while the window has the focus and holds the cursor ([`CursorGrab`]), which a game
/// asks for when the player clicks into the window. The keys, and the buttons, sticks and
/// triggers of a gamepad, count only while the window has the focus.
///
/// The window loop of [`App::run`](crate::App::run) has one. A program that runs an app
/// without a window, and gets the reports from elsewhere, hands them over through one too: the
/// loop of a game that the editor plays in its Viewport does, with the reports that the editor
/// sends, among them the focus.
pub struct InputGate {
    /// The window has the focus. A window has it until it says otherwise, as for
    /// [`CursorGrab`].
    focused: bool,
}

impl Default for InputGate {
    fn default() -> Self {
        Self { focused: true }
    }
}

impl InputGate {
    /// Whether `report` reaches the game, while the cursor is held (`grabbed`) or not.
    fn passes(&self, report: &WindowReport, grabbed: bool) -> bool {
        match report {
            WindowReport::RawMotion { .. } => self.focused && grabbed,
            WindowReport::Key { .. } => self.focused,
            // Which gamepads there are is known without the focus. What a player does with
            // one in another program is not for this game.
            WindowReport::Gamepad { change, .. } => {
                self.focused || matches!(change, GamepadChange::Connected | GamepadChange::Removed)
            }
            _ => true,
        }
    }

    /// Notes the focus that `report` gives, and hands it over to `world` when it passes, as
    /// an event that the systems of the next frame read. Returns whether it passed.
    ///
    /// Nothing of the input is handed over while a recording plays in place of the devices
    /// ([`InputSource`]); a new size still is.
    pub fn admit(&mut self, world: &mut World, report: WindowReport) -> bool {
        if let WindowReport::Focused(focused) = report {
            self.focused = focused;
        }
        let grabbed = world
            .get_resource::<CursorGrab>()
            .is_some_and(CursorGrab::is_grabbed);
        let passes = self.passes(&report, grabbed);
        if passes {
            hand_over(world, report);
        }
        passes
    }
}

/// A route for live input after focus and capture checks, before playback
/// suppresses the devices. Return true to keep the report out of gameplay.
/// The input plugin uses this to serve a loading view (REQ-INPUT-020).
#[doc(hidden)]
pub struct InputRoute(pub fn(&mut World, WindowReport) -> bool);
crate::resource!(InputRoute);

/// Gives what devices that the window does not know did since the last call. The window loop
/// calls it before each frame, and before the window gets or loses the focus, and hands the
/// reports over through its [`InputGate`]. A program
/// without a window does not call it, so a test never reads a device of the machine. The
/// input plugin sets it, for gamepads (REQ-INPUT-021).
#[doc(hidden)]
pub struct InputPoll(pub fn(&mut World) -> Vec<WindowReport>);
crate::resource!(InputPoll);

/// Hands a report over to the world, unless it is input and a recording plays in place of the
/// devices (REQ-INPUT-015).
pub(crate) fn hand_over(world: &mut World, report: WindowReport) {
    let route = world.get_resource::<InputRoute>().map(|route| route.0);
    if report.is_input() && route.is_some_and(|take| take(world, report)) {
        return;
    }
    let held = world.get_resource::<InputSource>() == Some(&InputSource::Recording);
    if held && report.is_input() {
        return;
    }
    world.send_event(report);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, KeyCode, MouseButton};
    use crate::{GamepadAxis, GamepadButton};

    const MOTION: WindowReport = WindowReport::RawMotion { x: 4.0, y: -2.0 };
    const KEY: WindowReport = WindowReport::Key {
        key: KeyCode::W,
        pressed: true,
    };

    /// Which of `reports` the gate hands over to the world of `app`, checked against the
    /// events that the world got.
    fn admitted(gate: &mut InputGate, app: &mut App, reports: &[WindowReport]) -> Vec<bool> {
        reports
            .iter()
            .map(|&report| {
                let before = app.world().event_count::<WindowReport>();
                let passed = gate.admit(app.world_mut(), report);
                let after = app.world().event_count::<WindowReport>();
                assert_eq!(after - before, usize::from(passed), "{report:?}");
                passed
            })
            .collect()
    }

    fn grab(app: &mut App, grabbed: bool) {
        let mut cursor = app.world_mut().resource_mut::<CursorGrab>();
        if grabbed {
            assert!(cursor.grab());
        } else {
            cursor.release();
        }
    }

    #[test]
    fn req_input_018_the_motion_of_the_mouse_counts_only_while_the_cursor_is_held() {
        let mut app = App::new();
        let mut gate = InputGate::default();
        let free = admitted(&mut gate, &mut app, &[MOTION]);
        assert_eq!(free, [false], "the cursor is not held");

        grab(&mut app, true);
        let held = admitted(&mut gate, &mut app, &[MOTION]);
        assert_eq!(held, [true], "the cursor is held");

        grab(&mut app, false);
        let given_back = admitted(&mut gate, &mut app, &[MOTION]);
        assert_eq!(given_back, [false], "the cursor was given back");
    }

    /// The window that loses the focus: the hold of the cursor ends only in the next frame,
    /// when `CursorGrab` reads the report, but no motion and no key gets through before.
    #[test]
    fn req_input_018_nothing_of_the_mouse_and_the_keys_counts_without_the_focus() {
        let mut app = App::new();
        let mut gate = InputGate::default();
        grab(&mut app, true);
        let focused = admitted(&mut gate, &mut app, &[MOTION, KEY]);
        assert_eq!(focused, [true, true], "the window has the focus");

        let lost = admitted(&mut gate, &mut app, &[WindowReport::Focused(false)]);
        assert_eq!(lost, [true], "the focus itself gets through");
        assert!(app.world().resource::<CursorGrab>().is_grabbed());
        let without = admitted(&mut gate, &mut app, &[MOTION, KEY]);
        assert_eq!(without, [false, false], "without the focus");

        let back = [WindowReport::Focused(true), MOTION, KEY];
        let again = admitted(&mut gate, &mut app, &back);
        assert_eq!(again, [true, true, true], "with the focus again");
    }

    #[test]
    fn req_input_021_a_gamepad_counts_only_with_the_focus_but_is_known_without_it() {
        let mut app = App::new();
        let mut gate = InputGate::default();
        let of = |change| WindowReport::Gamepad { pad: 0, change };
        let reports = [
            of(GamepadChange::Connected),
            of(GamepadChange::Button {
                button: GamepadButton::South,
                pressed: true,
            }),
            of(GamepadChange::Axis {
                axis: GamepadAxis::RightTrigger,
                value: 1.0,
            }),
            of(GamepadChange::Removed),
        ];
        assert_eq!(admitted(&mut gate, &mut app, &reports), [true; 4]);
        admitted(&mut gate, &mut app, &[WindowReport::Focused(false)]);
        let without = admitted(&mut gate, &mut app, &reports);
        assert_eq!(without, [true, false, false, true]);
    }

    #[test]
    fn req_input_018_the_rest_of_the_input_gets_through_without_the_focus() {
        let mut app = App::new();
        let mut gate = InputGate::default();
        let others = [
            WindowReport::Focused(false),
            WindowReport::PointerMoved { x: 1.0, y: 2.0 },
            WindowReport::MouseButton {
                button: MouseButton::Left,
                pressed: true,
            },
            WindowReport::Scrolled {
                x: 0.0,
                y: 1.0,
                unit: crate::ScrollUnit::Lines,
                phase: crate::TouchPhase::Moved,
            },
            WindowReport::Resized {
                width: 640,
                height: 480,
            },
        ];
        let passed = admitted(&mut gate, &mut app, &others);
        assert_eq!(passed, [true; 5]);
    }
}
