//! The components of a vehicle: its tune, what the game asks of each wheel, and what each
//! wheel did (REQ-PHYS-041, REQ-PHYS-042, ADR-0214).

use glam::Vec3;
use serde::{Deserialize, Serialize};
use vibe_core::ecs::Entity;

/// The kind of surface of a collider, as a small number that the game gives a meaning:
/// `0` the road, `1` the grass beside it. A [`Vehicle`] has a grip for each kind. A
/// collider without the component is of kind `0`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SurfaceKind(pub u8);

/// One wheel of a [`Vehicle`]: where it is, its size, its spring and its tyre.
///
/// The wheel moves up and down along the up axis of the body. Its travel is zero at rest,
/// positive when the spring is pressed together and negative when the wheel hangs. At rest
/// the wheel carries `rest_load`, so a vehicle whose wheels have the shares of its weight
/// as their rest loads stands at rest.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wheel {
    /// Where the centre of the wheel is at rest, in the frame of the body, in metres.
    pub centre: Vec3,
    /// The radius of the tyre, in metres.
    pub radius: f32,
    /// The load that the wheel carries at rest, in N.
    pub rest_load: f32,
    /// The spring, in N for each metre of travel.
    pub spring: f32,
    /// The damper, in N for each m/s at which the travel changes.
    pub damper: f32,
    /// How far the wheel hangs under its rest, in metres. Lower than that it is in the air.
    pub droop: f32,
    /// How far the wheel goes up over its rest, in metres. There it is stopped, without a
    /// bounce.
    pub bump: f32,
    /// A second spring that is added to the first near the end of the travel, in N/m.
    pub second_spring: f32,
    /// The travel from which the second spring acts, in metres over the rest.
    pub second_from: f32,
    /// The slip angle, in radians, at which the tyre has its whole grip to the side. Under
    /// it the grip grows with the angle. `0` gives the whole grip at any angle: the wheel
    /// does not slide to the side until its grip is used up.
    pub peak_slip: f32,
}

impl Default for Wheel {
    /// A wheel of a small car: 0.3 m, on a spring of 30 kN/m that carries 3 kN.
    fn default() -> Self {
        Self {
            centre: Vec3::ZERO,
            radius: 0.3,
            rest_load: 3000.0,
            spring: 30_000.0,
            damper: 3000.0,
            droop: 0.08,
            bump: 0.08,
            second_spring: 0.0,
            second_from: 0.0,
            peak_slip: 0.0,
        }
    }
}

/// How a tyre shares its grip between the force along the wheel (driving and braking) and
/// the force to its side (turning), when the two together ask for more than it has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum GripSharing {
    /// Both give way by the same part.
    #[default]
    InProportion,
    /// Turning comes first. Driving and braking get what is left, and driving only this
    /// part of it (`0.94` keeps a reserve, so that full power does not make the tyre slide
    /// to the side).
    SideFirst {
        /// The part of what is left that driving gets, from 0 to 1.
        margin: f32,
    },
}

/// Makes a dynamic body a vehicle that stands and drives on wheels.
///
/// The body is carried by the wheels and not by its collider, which is a shell above the
/// ground. In each fixed step, before the step of the simulation, every wheel looks for
/// the ground under it, its spring pushes the body up, and its tyre pushes the body along
/// and across by what [`VehicleDrive`] asks, within its grip. [`VehicleState`] tells what
/// each wheel did. The system gives the entity the two components when it lacks them.
///
/// Forward is -Z of the body, up is +Y and right is +X.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vehicle {
    /// The wheels. [`VehicleDrive`] and [`VehicleState`] have them in the same order.
    pub wheels: Vec<Wheel>,
    /// The grip of a tyre on each [`SurfaceKind`], as a part of its load: `1.0` holds as
    /// much to the side as the wheel carries. The entry of a kind is at its number; a kind
    /// past the end has the grip of kind `0`.
    pub grip: Vec<f32>,
    /// How a tyre shares its grip between driving and turning.
    pub sharing: GripSharing,
    /// The steepest ground that a wheel stands on, in degrees between the ground and the
    /// floor of the body. A wheel does not stand on what is steeper, as a wall beside it.
    pub steepest_ground: f32,
    /// The most load that counts for the grip of a wheel, in rest loads. A landing presses
    /// a tyre with many times its rest load for a moment, and it does not hold that much
    /// more.
    pub most_load_for_grip: f32,
}

impl Default for Vehicle {
    fn default() -> Self {
        Self {
            wheels: Vec::new(),
            grip: vec![1.0],
            sharing: GripSharing::default(),
            steepest_ground: 60.0,
            most_load_for_grip: 3.0,
        }
    }
}

impl Vehicle {
    /// The grip of a tyre on a kind of surface.
    #[must_use]
    pub fn grip_on(&self, surface: SurfaceKind) -> f32 {
        let first = self.grip.first().copied().unwrap_or(1.0);
        self.grip
            .get(usize::from(surface.0))
            .copied()
            .unwrap_or(first)
    }
}

/// What the game asks of one wheel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WheelDrive {
    /// The angle of the wheel about the up axis of the body, in radians. A positive angle
    /// turns it to the left, as a turn about +Y does.
    pub steer: f32,
    /// The force with which the wheel drives the vehicle forward, in N. Negative drives
    /// it back.
    pub drive: f32,
    /// The most force with which the wheel brakes, in N, zero or more. A brake slows the
    /// wheel down to a stop and holds it there; it never turns it back.
    pub brake: f32,
    /// Multiplies the grip of the tyre. `1.0` is the grip of the tune.
    pub grip: f32,
}

impl Default for WheelDrive {
    fn default() -> Self {
        Self {
            steer: 0.0,
            drive: 0.0,
            brake: 0.0,
            grip: 1.0,
        }
    }
}

/// What the game asks of the wheels of a [`Vehicle`], in the order of its wheels. The
/// steps read it until the game changes it. A wheel without an entry is asked nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VehicleDrive {
    /// One entry for each wheel.
    pub wheels: Vec<WheelDrive>,
}

/// What one wheel did in the last fixed step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WheelState {
    /// The entity of the collider that the wheel stands on. `None` in the air.
    pub ground: Option<Entity>,
    /// The kind of surface of that collider.
    pub surface: SurfaceKind,
    /// The travel of the wheel, in metres: zero at rest, positive when pressed together.
    /// In the air it is the droop, negative.
    pub travel: f32,
    /// The force with which the wheel carries the body, in N.
    pub load: f32,
    /// The force of the tyre along the wheel, in N. Positive pushes the body forward.
    pub forward_force: f32,
    /// The force of the tyre to the side of the wheel, in N. Positive pushes the body to
    /// the right of the wheel.
    pub side_force: f32,
    /// The part of the grip of the tyre that the two forces use, from 0 to 1. At 1 the
    /// tyre slides.
    pub grip_used: f32,
    /// The slip angle, in radians: between where the wheel points and where it goes over
    /// the ground. Positive when it goes to the right of where it points.
    pub slip: f32,
    /// The speed of the wheel over the ground along where it points, in m/s.
    pub speed: f32,
    /// Where the tyre touches the ground, in the world.
    pub point: Vec3,
    /// The normal of the ground there, of length one.
    pub normal: Vec3,
    /// How far the wheel rolled, in radians, kept within one turn. For the picture.
    pub rolled: f32,
}

impl WheelState {
    /// Whether the wheel stands on ground.
    #[must_use]
    pub fn is_grounded(&self) -> bool {
        self.ground.is_some()
    }
}

/// What the wheels of a [`Vehicle`] did in the last fixed step, in the order of its
/// wheels. The system writes it; a game reads it for the picture, the sound and its rules.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VehicleState {
    /// One entry for each wheel.
    pub wheels: Vec<WheelState>,
}

impl VehicleState {
    /// How many wheels stand on ground.
    #[must_use]
    pub fn grounded(&self) -> usize {
        let wheels = self.wheels.iter();
        wheels.filter(|wheel| wheel.is_grounded()).count()
    }
}
