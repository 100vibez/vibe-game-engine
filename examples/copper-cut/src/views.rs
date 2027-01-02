//! The views of the drive: their round, their names, and the eyes that are fixed to the body
//! of the car. The rigs that follow the car are in [`crate::boom`].
//!
//! Places are in metres from the road under the middle between the axles.

use vibe_engine::prelude::*;

use crate::boom::{Rig, FAR, FRONT, NEAR};
use crate::chase::{SEAT, SEAT_DOWN};

/// A view that a driver chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Near behind the car.
    Near,
    /// Far and high behind the car.
    Far,
    /// Low behind a rear wheel, along the flank.
    Low,
    /// Over the bonnet, with the bonnet and both wings in the picture.
    Bonnet,
    /// At the front bumper. The body is not in the picture, its shadow is.
    Bumper,
    /// In the driver's seat.
    Seat,
    /// Before a front corner, looking back at the car: to look at it, not to drive.
    Front,
}

/// An eye that is fixed to the body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnBody {
    /// Where it is: to the right, over the road and behind the middle of the axles.
    pub at: Vec3,
    /// How far it looks down from the axis of the body, and to the left of it, in degrees.
    pub turned: (f32, f32),
    /// Its angle of view from top to bottom, in degrees.
    pub view: f32,
    /// The seconds in which its height over the road follows a shock. 0: it goes with the
    /// body at once.
    pub shock: f32,
}

/// What a view has its eye on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mount {
    /// A rig that follows the car.
    Rig(&'static Rig),
    /// The body, inside the box that nothing solid enters.
    Body(OnBody),
    /// The body, but outside its box: something solid can be where the eye is.
    Beside(OnBody),
}

/// Low behind the rear wheel, on the right side. On the left it is mirrored.
pub const LOW: OnBody = OnBody {
    at: Vec3::new(1.45, 0.55, 3.10),
    turned: (1.0, 5.0),
    view: 60.0,
    shock: 0.08,
};
/// Over the bonnet, 0.15 m under the top of the box of the body.
pub const BONNET: OnBody = OnBody {
    at: Vec3::new(0.0, 1.06, -1.15),
    turned: (4.0, 0.0),
    view: 60.0,
    shock: 0.0,
};
/// At the front bumper, 0.19 m behind the front face of the box of the body.
pub const BUMPER: OnBody = OnBody {
    at: Vec3::new(0.0, 0.45, -2.25),
    turned: (1.0, 0.0),
    view: 65.0,
    shock: 0.0,
};
/// The eye of the driver.
const DRIVER: OnBody = OnBody {
    at: SEAT.0,
    turned: (SEAT_DOWN, 0.0),
    view: SEAT.1,
    shock: SEAT.2,
};

impl OnBody {
    /// How the eye is turned from the body, on the right side (1) or mirrored (-1).
    #[must_use]
    pub fn turn(&self, side: f32) -> Quat {
        let (down, left) = (self.turned.0.to_radians(), self.turned.1.to_radians());
        Quat::from_rotation_y(left * side) * Quat::from_rotation_x(-down)
    }
}

impl View {
    /// The views in their round: the keys 1 to 6.
    pub const ROUND: [Self; 6] = [
        Self::Near,
        Self::Far,
        Self::Low,
        Self::Bonnet,
        Self::Bumper,
        Self::Seat,
    ];
    /// The view that no key chooses yet. When the nose of the car is at a wall, a corner of the
    /// car can be behind this camera: `tests/views.rs` tells in which frames. When it keeps the
    /// limits of the others it goes to the end of the round.
    pub const COMING: Self = Self::Front;

    /// The name that is shown when the view is chosen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Near => "Near",
            Self::Far => "Far and high",
            Self::Low => "Low behind the wheel",
            Self::Bonnet => "Bonnet",
            Self::Bumper => "Bumper",
            Self::Seat => "Driver's seat",
            Self::Front => "From the front",
        }
    }

    /// Its number in the round, from 0. That of [`View::COMING`] is the one after the last.
    #[must_use]
    pub fn number(self) -> usize {
        let at = Self::ROUND.iter().position(|view| *view == self);
        at.unwrap_or(Self::ROUND.len())
    }

    /// The view so many places on in the round, or back.
    #[must_use]
    pub fn on(self, places: isize) -> Self {
        let round = Self::ROUND.len().cast_signed();
        let at = (self.number().cast_signed() + places).rem_euclid(round);
        Self::ROUND[at.unsigned_abs()]
    }

    /// What its eye is on.
    #[must_use]
    pub const fn mount(self) -> Mount {
        match self {
            Self::Near => Mount::Rig(&NEAR),
            Self::Far => Mount::Rig(&FAR),
            Self::Front => Mount::Rig(&FRONT),
            Self::Low => Mount::Beside(LOW),
            Self::Bonnet => Mount::Body(BONNET),
            Self::Bumper => Mount::Body(BUMPER),
            Self::Seat => Mount::Body(DRIVER),
        }
    }

    /// Whether the mouse, Q and E look around the car.
    #[must_use]
    pub const fn looks_around(self) -> bool {
        matches!(self, Self::Near | Self::Far)
    }

    /// Whether the body of the car is in the picture, and not only its shadow.
    #[must_use]
    pub const fn shows_the_body(self) -> bool {
        !matches!(self, Self::Bumper)
    }
}

/// The keys of the views, in their round.
pub(crate) const KEYS: [KeyCode; View::ROUND.len()] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];

/// The view that the keys choose: C the next in the round, V the one before, 1 to 6 each.
#[must_use]
pub fn by_key(keyboard: &Keyboard, now: View) -> Option<View> {
    if keyboard.just_pressed(KeyCode::C) {
        return Some(now.on(1));
    }
    if keyboard.just_pressed(KeyCode::V) {
        return Some(now.on(-1));
    }
    let number = KEYS.iter().position(|key| keyboard.just_pressed(*key))?;
    Some(View::ROUND[number])
}

/// The view that the settings of a film choose: the number that `COPPER_FILM_VIEW` gives, as
/// the key has it, or the seat with `COPPER_FILM_SEAT`. Else the first one behind the car.
#[must_use]
pub fn by_setting(number: Option<&str>, is_seat: bool) -> View {
    let number = number.and_then(|number| number.parse::<usize>().ok());
    let asked = number.and_then(|number| View::ROUND.get(number.checked_sub(1)?));
    let other = if is_seat { View::Seat } else { View::Near };
    asked.copied().unwrap_or(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::{BODY, NOSE};

    #[test]
    fn the_round_goes_on_and_back_through_every_view() {
        let mut view = View::Near;
        for wanted in View::ROUND {
            assert_eq!(view, wanted);
            assert_eq!(view.on(1).on(-1), view);
            view = view.on(1);
        }
        assert_eq!(view, View::Near);
        assert_eq!(View::Near.on(-1), View::Seat);
        // No key comes to the view that is not ready.
        assert!(!View::ROUND.contains(&View::COMING));
        assert_eq!(View::COMING.number(), View::ROUND.len());
    }

    #[test]
    fn the_eyes_on_the_body_are_a_hand_inside_its_box() {
        let (wide, high, long, floor) = BODY;
        for eye in [BONNET, BUMPER] {
            let ahead = -eye.at.z;
            let from_faces = [
                wide / 2.0 - eye.at.x.abs(),
                high - eye.at.y,
                eye.at.y - floor,
                NOSE - ahead,
                ahead - (NOSE - long),
            ];
            for from in from_faces {
                assert!(from >= 0.15, "{from} m from a face: {eye:?}");
            }
        }
    }
}
