//! What a gamepad asks for, beside the keys: the left stick steers, the triggers are the
//! pedals, and a button each for what a driver needs on the way.

use vibe_engine::input::{Gamepad, GamepadButton, Gamepads, Stick};
use vibe_engine::prelude::*;

use crate::driving::{reach, Controls};

/// How soft the middle of the stick is: the steering is this power of its way. Half of the
/// way gives a third of the steering, and the end gives all of it.
const CURVE: f32 = 1.6;
/// How far the look turns with the right stick at its end, as a mouse that moves so many
/// pixels in a second.
const LOOK: f32 = 900.0;

/// The buttons, by their place. What is printed on them differs, so the title names both.
const GO_ON: GamepadButton = GamepadButton::South;
const BACK_ON_ROAD: GamepadButton = GamepadButton::East;
const NEXT_VIEW: GamepadButton = GamepadButton::North;
const TO_THE_START: GamepadButton = GamepadButton::Select;
const PAUSE: GamepadButton = GamepadButton::Start;

/// The two lines of the title for somebody with a gamepad.
pub const TITLE: (&str, &str) = (
    "Right trigger  throttle      Left trigger  brake      Left stick  steering      \
     A or cross  start",
    "B or circle  back on the road      Select  to the start      Start  pause      \
     Y or triangle  views      Right stick  look in views 1 and 2",
);
/// The line under the word of the pause.
pub const PAUSED: &str = "A or cross  go on      Select  to the start";
/// The line under the time at the finish.
pub const AGAIN: &str = "A or cross  drive again";

/// How far to a side the stick is when somebody means to steer, as a part of its way behind the
/// dead zone.
const ASIDE: f32 = 0.1;

/// What the gamepad in hand asks for in a frame. Without one, nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Asked {
    /// Whether there is a gamepad.
    pub is_there: bool,
    /// Start, go on, or again, as Enter.
    pub enter: bool,
    /// Pause, or go on, as Escape.
    pub pause: bool,
    /// To the start, as Backspace.
    pub to_start: bool,
    /// Back on the road, as R.
    pub back_on_road: bool,
    /// The next view, as C.
    pub next_view: bool,
    /// The left stick, from -1 at the left to 1 at the right.
    stick: f32,
    /// The right trigger and the left one, from 0 to 1.
    pedals: (f32, f32),
    /// The right stick, to the right and up.
    look: (f32, f32),
}

impl Asked {
    /// What the gamepad that was used last asks for.
    #[must_use]
    pub fn of(pads: &Gamepads) -> Self {
        pads.in_hand().map_or_else(Self::default, Self::read)
    }

    fn read(pad: &Gamepad) -> Self {
        Self {
            is_there: true,
            enter: pad.just_pressed(GO_ON),
            pause: pad.just_pressed(PAUSE),
            to_start: pad.just_pressed(TO_THE_START),
            back_on_road: pad.just_pressed(BACK_ON_ROAD),
            next_view: pad.just_pressed(NEXT_VIEW),
            stick: pad.stick(Stick::Left).0,
            pedals: (pad.right_trigger(), pad.left_trigger()),
            look: pad.stick(Stick::Right),
        }
    }

    /// The controls of the keys and of the gamepad together: of the steering and of each pedal
    /// the one that asks for more counts, and the key when both ask for the same. At its end
    /// the stick asks for as much as a held key does, a little over what dry tyres hold at that
    /// speed.
    #[must_use]
    pub fn with(&self, keys: Controls, speed: f32) -> Controls {
        let by_stick = -self.stick.signum() * self.stick.abs().powf(CURVE) * reach(speed);
        let steer = if by_stick.abs() > keys.steer.abs() {
            by_stick
        } else {
            keys.steer
        };
        Controls {
            steer,
            throttle: keys.throttle.max(self.pedals.0),
            brake: keys.brake.max(self.pedals.1),
        }
    }

    /// How far the right stick turns the look in a frame, as a mouse to the right and down.
    /// `None` while nobody moves it.
    #[must_use]
    pub fn drag(&self, seconds: f32) -> Option<(f32, f32)> {
        let far = LOOK * seconds;
        (self.look != (0.0, 0.0)).then_some((self.look.0 * far, -self.look.1 * far))
    }

    /// Whether a pedal is pressed from rest in this frame, or the stick moved to a side: who was
    /// driven by the program until now drives from here on.
    ///
    /// As with the keys a fresh press counts. A pedal that is down already takes nothing, also
    /// when it is pressed farther, until it was let go. A stick that is thrown from one side to
    /// the other counts, and a hair to the side of one that is pushed straight on does not.
    #[must_use]
    fn takes_over(&self, before: &Self) -> bool {
        let moves = |now: f32, before: f32| now != 0.0 && before == 0.0;
        let side = |stick: f32| {
            if stick.abs() > ASIDE {
                stick.signum()
            } else {
                0.0
            }
        };
        let steers = side(self.stick);
        (steers != 0.0 && steers != side(before.stick))
            || moves(self.pedals.0, before.pedals.0)
            || moves(self.pedals.1, before.pedals.1)
    }

    /// Whether somebody drives with it in this frame.
    #[must_use]
    pub fn drives(&self) -> bool {
        self.enter || self.stick != 0.0 || self.pedals != (0.0, 0.0)
    }
}

/// What each gamepad asked for in the frame before, by its number.
#[derive(Debug, Default)]
pub struct Before(Vec<(u32, Asked)>);
resource!(Before);

impl Before {
    /// Whether the driver takes the car from the program in this frame with the gamepad in hand
    /// ([`Asked::takes_over`]), and keeps this frame for the next one. A gamepad is asked what it
    /// did itself: one that comes into the hand with a pedal down has not pressed it anew.
    pub(crate) fn is_taken_over(&mut self, pads: &Gamepads) -> bool {
        let now = pads.iter().map(|pad| (pad.id(), Asked::read(pad)));
        let before = std::mem::replace(&mut self.0, now.collect());
        let Some(pad) = pads.in_hand() else {
            return false;
        };
        let before = before.iter().find(|(id, _)| *id == pad.id());
        before.is_some_and(|(_, before)| Asked::read(pad).takes_over(before))
    }
}

#[cfg(test)]
mod tests {
    use vibe_engine::input::{GamepadAxis, GamepadChange};

    use super::*;
    use crate::driving::{Driver, KeySteering};

    const KEYS: Controls = Controls {
        steer: 0.4,
        throttle: 1.0,
        brake: 0.0,
    };

    fn stick(stick: f32) -> Asked {
        Asked {
            is_there: true,
            stick,
            ..Asked::default()
        }
    }

    #[test]
    fn without_a_gamepad_the_keys_drive_to_the_bit() {
        for speed in [0.0, 13.7, 40.0] {
            assert_eq!(Asked::default().with(KEYS, speed), KEYS);
        }
        assert_eq!(Asked::default().drag(0.1), None);
    }

    #[test]
    fn the_stick_steers_to_its_side_and_is_soft_in_the_middle() {
        let speed = 30.0;
        let steer = |at| stick(at).with(Controls::default(), speed).steer;
        // Positive is to the left for the car, and to the right for the stick.
        assert!(steer(1.0) < 0.0 && steer(-1.0) > 0.0);
        assert!((steer(-1.0) - reach(speed)).abs() < 1e-6, "as far as a key");
        assert!((steer(-0.5) + steer(0.5)).abs() < 1e-6);
        let half = steer(-0.5) / steer(-1.0);
        assert!((0.30..0.36).contains(&half), "half of the way gives {half}");
        assert!(steer(-0.2) < steer(-0.3), "more way, more steering");
    }

    /// A stick that is held over when the game opens reads 0 until it moves (REQ-INPUT-021), so
    /// 0 is no wish to go straight on.
    #[test]
    fn a_stick_that_has_said_nothing_yet_takes_no_steering_from_the_keys() {
        let mut pads = Gamepads::default();
        pads.process(0, GamepadChange::Connected);
        let asked = Asked::of(&pads);
        assert!(asked.is_there && !asked.drives());
        assert_eq!(asked.with(KEYS, 30.0), KEYS);

        let (axis, value) = (GamepadAxis::LeftStickX, 1.0);
        pads.process(0, GamepadChange::Axis { axis, value });
        assert!(Asked::of(&pads).with(KEYS, 0.0).steer < 0.0, "it moved");
    }

    /// A stick pushed straight on leaves its dead zone with a hair to one side.
    #[test]
    fn a_stick_pushed_straight_on_leaves_the_steering_to_a_held_key() {
        let mut pads = Gamepads::default();
        pads.process(0, GamepadChange::Connected);
        for (axis, value) in [
            (GamepadAxis::LeftStickX, 0.01),
            (GamepadAxis::LeftStickY, 0.25),
        ] {
            pads.process(0, GamepadChange::Axis { axis, value });
        }
        let asked = Asked::of(&pads);
        assert!(asked.stick > 0.0, "out of the dead zone: {}", asked.stick);
        assert_eq!(asked.with(KEYS, 0.0).steer, KEYS.steer);
        // Alone it steers by that hair, and at its end it goes against a key that asks for less.
        assert!(asked.with(Controls::default(), 0.0).steer < 0.0);
        assert!(stick(1.0).with(KEYS, 0.0).steer < 0.0);
    }

    /// The steering of a key goes back to the middle when the key is released, and the stick
    /// has it from the frame on in which it asks for more. The wheels follow without a jump.
    #[test]
    fn the_stick_has_the_steering_soon_after_a_key_to_the_other_side_is_released() {
        const FRAME: f32 = 1.0 / 60.0;
        for (speed, way) in [(5.0, 0.3), (25.0, 0.3), (25.0, 0.9)] {
            let (mut keys, mut driver) = (KeySteering::default(), Driver::default());
            // What is asked for in a frame, and where the wheels are after it.
            let mut frame = |key: f32| {
                let steer = keys.step(key, speed, FRAME);
                let asked = stick(-way).with(Controls { steer, ..KEYS }, speed);
                driver.step(asked, speed, None, FRAME);
                (asked.steer, driver.steer)
            };
            // D is held to its end: it asks for more than the stick, and the car goes right.
            let held = (0..60).map(|_| frame(-1.0)).last().expect("frames");
            assert_eq!(held.0, -reach(speed));
            let after: Vec<(f32, f32)> = (0..60).map(|_| frame(0.0)).collect();
            let turns = after.iter().position(|(asked, _)| *asked > 0.0);
            let turns = turns.expect("the stick never had it");
            // 0.18 s is the whole way back of a key. The wheels may take longer.
            assert!(turns <= 11, "{turns} frames at {speed} m/s, stick at {way}");
            assert!(after[..turns].iter().all(|(asked, _)| *asked < 0.0));
            let last = after[59];
            assert!(after[turns..].iter().all(|(asked, _)| *asked == last.0));
            assert!((last.1 - last.0).abs() < 0.01 * reach(speed), "{last:?}");
            let mut before = held.1;
            for (asked, wheels) in after {
                let (way, all) = (wheels - before, asked - before);
                assert!(way * all >= 0.0 && way.abs() <= 0.5 * all.abs() + 1e-6);
                before = wheels;
            }
        }
    }

    #[test]
    fn the_pedal_that_is_pressed_farther_counts() {
        let pedals = |throttle, brake| Asked {
            pedals: (throttle, brake),
            ..stick(0.0)
        };
        let both = pedals(0.3, 0.6).with(KEYS, 20.0);
        assert_eq!((both.throttle, both.brake, both.steer), (1.0, 0.6, 0.4));
        let alone = pedals(0.3, 0.0).with(Controls::default(), 20.0);
        assert_eq!((alone.throttle, alone.brake), (0.3, 0.0));
    }

    #[test]
    fn the_right_stick_looks_as_the_mouse_does() {
        let look = Asked {
            look: (0.5, 1.0),
            ..stick(0.0)
        };
        assert_eq!(look.drag(0.1), Some((45.0, -90.0)));
    }
}
