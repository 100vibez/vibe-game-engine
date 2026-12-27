//! The mass of a body, given in numbers (REQ-PHYS-040).

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// The mass, the centre of mass and the inertia of a body, given in numbers.
///
/// Without it a body takes its mass from the shape and the density of its collider. With
/// it the body has exactly what the component says, and the density of the collider does
/// not count. A vehicle is tuned this way: its mass and the height of its centre of mass
/// are known, and its collision shell is only a shape.
///
/// ```
/// use glam::Vec3;
/// use vibe_physics::BodyMass;
///
/// // A kart of 190 kg whose centre of mass is 0.27 m over its origin.
/// let mass = BodyMass::new(190.0, Vec3::new(90.0, 99.0, 72.0))
///     .with_centre(Vec3::new(0.0, 0.27, 0.0));
/// assert_eq!(mass.mass, 190.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyMass {
    /// The mass, in kg.
    pub mass: f32,
    /// The centre of mass in the frame of the body, in metres. The scale of the entity does
    /// not change it.
    pub centre: Vec3,
    /// The inertia about the centre of mass, for a turn about the X, the Y and the Z axis of
    /// the body, in kg·m².
    pub inertia: Vec3,
}

impl Default for BodyMass {
    /// One kilogram at the origin of the body, with an inertia of one about each axis.
    fn default() -> Self {
        Self {
            mass: 1.0,
            centre: Vec3::ZERO,
            inertia: Vec3::ONE,
        }
    }
}

impl BodyMass {
    /// A mass in kg and an inertia in kg·m² about the three axes of the body, with the
    /// centre of mass at the origin of the body.
    #[must_use]
    pub fn new(mass: f32, inertia: Vec3) -> Self {
        Self {
            mass,
            centre: Vec3::ZERO,
            inertia,
        }
    }

    /// Puts the centre of mass at a place in the frame of the body, in metres.
    #[must_use]
    pub fn with_centre(mut self, centre: Vec3) -> Self {
        self.centre = centre;
        self
    }

    /// The mass and the inertia of a box of one density with these sides, in metres: what a
    /// first tune of a vehicle uses when only its mass and its size are known.
    #[must_use]
    pub fn of_box(mass: f32, sides: Vec3) -> Self {
        let squares = sides * sides;
        let inertia = Vec3::new(
            squares.y + squares.z,
            squares.x + squares.z,
            squares.x + squares.y,
        ) * (mass / 12.0);
        Self::new(mass, inertia)
    }
}
