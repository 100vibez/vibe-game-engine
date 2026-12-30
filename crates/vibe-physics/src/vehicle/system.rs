//! The system that carries the vehicles on their wheels in the fixed step (REQ-PHYS-041,
//! REQ-PHYS-042, ADR-0214).

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::f32::consts::TAU;

use crate::rapier::dynamics::{RigidBody, RigidBodyHandle};
use crate::rapier::pipeline::{QueryFilter as LibraryFilter, QueryFilterFlags};
use glam::Vec3;
use vibe_core::ecs::{Active, Commands, Entity, Mut, Query, RemovedComponents, Res, ResMut};
use vibe_core::Time;

use super::carry::Steepest;
use super::components::{
    SurfaceKind, Vehicle, VehicleDrive, VehicleState, Wheel, WheelDrive, WheelState,
};
use super::contact::{ground_under, Frame, Touch};
use super::math::{angle_of, sin_cos, turned, unit};
use super::solve::{solve, Moving, Patch};
use crate::components::ExternalForce;
use crate::config::PhysicsConfig;
use crate::world::PhysicsWorld;

/// What the system reads and writes of a vehicle.
type Found = (
    Entity,
    &'static Vehicle,
    Option<&'static VehicleDrive>,
    Option<&'static mut VehicleState>,
);

/// Carries each [`Vehicle`] on its wheels, drives it by its [`VehicleDrive`], and writes
/// its [`VehicleState`].
///
/// It runs in the phase `FixedStep`, before the step of the simulation: it changes the
/// speed with which the body goes into the step. While a wheel stands on ground it also
/// adds the gravity of the step, and holds the body with a force against the gravity that
/// the simulation would add. It gives a vehicle without a
/// `VehicleDrive` or a `VehicleState` these components.
///
/// A vehicle needs a dynamic body. A body that sleeps is left alone until a wheel is asked
/// to drive. Nothing moves while `PhysicsConfig::paused` is set.
pub fn drive_vehicles(
    config: Res<PhysicsConfig>,
    time: Res<Time>,
    mut world: ResMut<PhysicsWorld>,
    mut vehicles: Query<Found, Active>,
    surfaces: Query<&SurfaceKind>,
    forces: Query<&ExternalForce>,
    mut removed: RemovedComponents<Vehicle>,
    mut commands: Commands,
) {
    let length = time.delta_secs();
    if config.paused || length <= 0.0 {
        return;
    }
    // A body that lost its wheels is no longer pushed by them. With an `ExternalForce` its
    // force was set anew before this system.
    for entity in crate::order::by_entity(removed.read(), |entity| *entity) {
        let body = world.body_mut(entity);
        if let Some(body) = body.filter(|_| forces.get(entity).is_none()) {
            let_go(body);
        }
    }
    let surface = |entity: Entity| surfaces.get(entity).copied().unwrap_or_default();
    // In the order of the entities: two vehicles on one movable ground push it in the
    // same order in every run (`order`).
    let vehicles = crate::order::by_entity(vehicles.iter_mut(), |found| found.0);
    for (entity, vehicle, drive, state) in vehicles {
        let step = Step {
            vehicle,
            drive: drive.map_or(&[][..], |drive| drive.wheels.as_slice()),
            gravity: config.gravity,
            length,
            owns_force: forces.get(entity).is_none(),
        };
        let before = state
            .as_deref()
            .map_or(&[][..], |state| state.wheels.as_slice());
        let after = step.run(&mut world, entity, before, &surface);
        finish(entity, drive.is_none(), state, after, &mut commands);
    }
}

/// Writes the state, and gives the entity the components that it lacks.
fn finish(
    entity: Entity,
    lacks_drive: bool,
    state: Option<Mut<VehicleState>>,
    after: Option<VehicleState>,
    commands: &mut Commands,
) {
    if lacks_drive {
        commands.insert(entity, VehicleDrive::default());
    }
    match (state, after) {
        (Some(mut state), Some(after)) if *state != after => *state = after,
        (None, after) => commands.insert(entity, after.unwrap_or_default()),
        _ => {}
    }
}

/// The speed, in m/s and in rad/s, under which a vehicle may fall asleep. The simulation
/// lets a body sleep under a speed at which a soft spring still moves by millimetres.
const STILL: f32 = 0.01;

/// What gravity does to a body in one step.
struct Pull {
    /// The force of gravity on the body, in N.
    weight: Vec3,
    /// The speed that gravity adds in the step, in m/s. Nothing along an axis that is
    /// locked.
    fall: Vec3,
    /// Whether the body moves faster than [`STILL`].
    is_moving: bool,
}

/// A wheel that stands on ground in this step.
struct Standing {
    /// Which wheel of the vehicle it is.
    wheel: usize,
    /// The ground under it.
    touch: Touch,
    /// The body of the ground, when it has one.
    ground: Option<RigidBodyHandle>,
    /// The force of its spring and its damper, in N.
    load: f32,
    /// Its slip angle, in radians.
    slip: f32,
}

/// One fixed step of one vehicle.
struct Step<'a> {
    vehicle: &'a Vehicle,
    drive: &'a [WheelDrive],
    gravity: Vec3,
    length: f32,
    /// Whether nothing else gives the body a force: then the force of the step before is
    /// taken away here.
    owns_force: bool,
}

impl Step<'_> {
    /// Moves the body by its wheels, and says what each wheel did. `None` for a vehicle
    /// that is left alone: without a dynamic body, or asleep.
    ///
    /// The tyres and the stops at the end of the bump are found for the speed that the
    /// body has at the end of the step, with gravity. The simulation adds gravity in parts
    /// of a step and moves the body between them: a push that came all at once, against a
    /// gravity that comes in parts, lifts a vehicle at rest a little in every step. So
    /// while a wheel stands on ground this system adds the gravity of the step itself, and
    /// gives the body a force that takes the gravity of the simulation away. In the air
    /// the body is left to the simulation, and falls as any other body.
    fn run(
        &self,
        world: &mut PhysicsWorld,
        entity: Entity,
        before: &[WheelState],
        surface: &dyn Fn(Entity) -> SurfaceKind,
    ) -> Option<VehicleState> {
        let handle = world.body_handle(entity)?;
        let body = world.bodies.get(handle)?;
        if !body.is_dynamic() || !body.is_enabled() {
            return None;
        }
        let is_driven = self.drive.iter().any(|wheel| wheel.drive != 0.0);
        if body.is_sleeping() && !is_driven {
            return None;
        }
        let mut moving = Moving::of(body);
        let pull = self.pull(body, &moving);
        let (mut standing, mut patches) = self.look(world, entity, handle, &moving);
        if !standing.is_empty() {
            for (wheel, patch) in standing.iter().zip(&patches) {
                moving.push(patch.normal * (wheel.load * self.length), patch.point);
            }
            moving.linear += pull.fall;
            self.grip(&moving, &mut standing, &mut patches, surface);
            solve(&mut moving, &mut patches, self.vehicle.sharing);
        }
        let after = self.state(&moving, &standing, &patches, before, surface);
        let body = world.bodies.get_mut(handle)?;
        self.hand_over(body, &moving, &pull, standing.is_empty());
        self.push_the_ground(world, &standing, &patches);
        Some(after)
    }

    /// What gravity does to the body in this step, and whether the body still moves.
    fn pull(&self, body: &RigidBody, moving: &Moving) -> Pull {
        let gravity = self.gravity * body.gravity_scale();
        let speed = body
            .linvel()
            .length_squared()
            .max(body.angvel().length_squared());
        Pull {
            weight: gravity * body.mass(),
            fall: gravity * moving.freedom(body.mass()) * self.length,
            is_moving: speed > STILL * STILL,
        }
    }

    /// Gives the body the speed that its wheels leave it, and the force that takes the
    /// gravity of the simulation away. A body in the air is left to the simulation.
    fn hand_over(&self, body: &mut RigidBody, moving: &Moving, pull: &Pull, in_the_air: bool) {
        if self.owns_force {
            let_go(body);
        }
        if in_the_air {
            return;
        }
        // A body that still moves on its springs does not fall asleep where it is.
        if body.is_sleeping() || pull.is_moving {
            body.wake_up(true);
        }
        body.add_force(-pull.weight, false);
        body.set_linvel(moving.linear, false);
        body.set_angvel(moving.angular, false);
    }

    /// The wheels that stand on ground, each with the load of its spring and with its
    /// contact, which has no grip yet. A wheel that stands on two grounds, one that fades
    /// and the one under it, is there once for each, one after the other.
    fn look(
        &self,
        world: &PhysicsWorld,
        entity: Entity,
        handle: RigidBodyHandle,
        moving: &Moving,
    ) -> (Vec<Standing>, Vec<Patch>) {
        let body = &world.bodies[handle];
        let rotation = *body.rotation();
        let frame = Frame {
            origin: body.translation(),
            rotation,
            up: turned(rotation, Vec3::Y),
        };
        let own = world.collider_handle(entity);
        let own = own.and_then(|own| world.colliders.get(own));
        let filter = LibraryFilter {
            flags: QueryFilterFlags::EXCLUDE_SENSORS,
            groups: own.map(|own| own.collision_groups()),
            exclude_rigid_body: Some(handle),
            ..LibraryFilter::default()
        };
        let steepest = Steepest::new(self.vehicle.steepest_ground);
        let mut standing = Vec::with_capacity(self.vehicle.wheels.len());
        let mut patches = Vec::with_capacity(self.vehicle.wheels.len());
        let mut found = Vec::new();
        for (index, wheel) in self.vehicle.wheels.iter().enumerate() {
            let touches = ground_under(world, filter, &frame, wheel, &steepest, &mut found);
            let stood = |touch| self.stand(world, (&frame, moving), (index, wheel), touch);
            for (stood, patch) in touches.filter_map(stood) {
                standing.push(stood);
                patches.push(patch);
            }
        }
        (standing, patches)
    }

    /// A wheel on one ground under it: the load of its spring there, and its contact, which
    /// has no grip yet. `None` for ground that the wheel points straight into.
    fn stand(
        &self,
        world: &PhysicsWorld,
        (frame, moving): (&Frame, &Moving),
        (index, wheel): (usize, &Wheel),
        touch: Touch,
    ) -> Option<(Standing, Patch)> {
        let ground = world.collider_handle(touch.entity);
        let ground = ground.and_then(|ground| world.colliders.get(ground)?.parent());
        let body = ground.and_then(|ground| world.bodies.get(ground));
        let speed = body.map_or(Vec3::ZERO, |body| body.velocity_at_point(touch.point));
        let mut patch = self.patch(frame, index, wheel, (&touch, speed))?;
        let whole = load(wheel, &touch, &patch, moving);
        patch.eased = whole * (1.0 - touch.weight) * self.length;
        let standing = Standing {
            wheel: index,
            load: whole * touch.weight,
            touch,
            ground,
            slip: 0.0,
        };
        Some((standing, patch))
    }

    /// The contact of a wheel with ground that moves at `ground_speed`: where the wheel
    /// points along the ground, and what is asked of it, shared out when the wheel stands
    /// on two grounds. `None` for ground that the wheel points straight into.
    fn patch(
        &self,
        frame: &Frame,
        index: usize,
        wheel: &Wheel,
        (touch, ground_speed): (&Touch, Vec3),
    ) -> Option<Patch> {
        let asked = self.drive.get(index).copied().unwrap_or_default();
        let (sine, cosine) = sin_cos(asked.steer);
        let heading = turned(frame.rotation, Vec3::new(-sine, 0.0, -cosine));
        let forward = unit(heading - touch.normal * touch.normal.dot(heading))?;
        Some(Patch {
            point: touch.point,
            normal: touch.normal,
            forward,
            side: forward.cross(touch.normal),
            ground_speed,
            fastest_approach: (wheel.bump - touch.travel) / self.length,
            weight: touch.weight,
            eased: 0.0,
            grip: 0.0,
            side_grip: 0.0,
            drive: asked.drive * self.length * touch.part,
            brake: asked.brake.max(0.0) * self.length * touch.part,
            stop: 0.0,
            braked: 0.0,
            along: 0.0,
            across: 0.0,
        })
    }

    /// Gives each contact its grip, from the load of its wheel, the kind of its ground
    /// and its slip angle.
    fn grip(
        &self,
        moving: &Moving,
        standing: &mut [Standing],
        patches: &mut [Patch],
        surface: &dyn Fn(Entity) -> SurfaceKind,
    ) {
        for (found, patch) in standing.iter_mut().zip(patches) {
            let wheel = &self.vehicle.wheels[found.wheel];
            let asked = self.drive.get(found.wheel).copied().unwrap_or_default();
            let slide = patch.slide(moving);
            found.slip = angle_of(slide.dot(patch.side), slide.dot(patch.forward).abs());
            let most = self.vehicle.most_load_for_grip * wheel.rest_load * found.touch.weight;
            let counted = found.load.min(most);
            let grip = self.vehicle.grip_on(surface(found.touch.entity)) * asked.grip;
            patch.grip = (grip * counted * self.length).max(0.0);
            let part = if wheel.peak_slip > 0.0 {
                (found.slip.abs() / wheel.peak_slip).min(1.0)
            } else {
                1.0
            };
            patch.side_grip = patch.grip * part;
        }
    }

    /// What each wheel did in this step.
    fn state(
        &self,
        moving: &Moving,
        standing: &[Standing],
        patches: &[Patch],
        before: &[WheelState],
        surface: &dyn Fn(Entity) -> SurfaceKind,
    ) -> VehicleState {
        let in_the_air = |(index, wheel): (usize, &Wheel)| WheelState {
            travel: -wheel.droop,
            rolled: before.get(index).map_or(0.0, |wheel| wheel.rolled),
            ..WheelState::default()
        };
        let wheels = self.vehicle.wheels.iter().enumerate();
        let mut wheels: Vec<WheelState> = wheels.map(in_the_air).collect();
        // The wheel of the contact before, and the most that one ground carries of it.
        let mut before = (usize::MAX, 0.0_f32);
        for (found, patch) in standing.iter().zip(patches) {
            let speed = patch.slide(moving).dot(patch.forward);
            let rolled = speed * self.length / self.vehicle.wheels[found.wheel].radius;
            let used = (patch.along * patch.along + patch.across * patch.across).sqrt();
            let state = &mut wheels[found.wheel];
            let on_this = WheelState {
                ground: Some(found.touch.entity),
                surface: surface(found.touch.entity),
                travel: found.touch.travel,
                load: found.load + patch.stop / self.length,
                forward_force: patch.along / self.length,
                side_force: patch.across / self.length,
                grip_used: if patch.grip > 0.0 {
                    used / patch.grip
                } else {
                    0.0
                },
                slip: found.slip,
                speed,
                point: patch.point,
                normal: patch.normal,
                rolled: (state.rolled + rolled).rem_euclid(TAU),
            };
            let weight = found.touch.weight;
            if before.0 == found.wheel {
                *state = on_both(*state, on_this, weight > before.1);
                before.1 = before.1.max(weight);
            } else {
                *state = on_this;
                before = (found.wheel, weight);
            }
        }
        VehicleState { wheels }
    }

    /// Pushes each movable ground back with what its wheel pushed the vehicle.
    fn push_the_ground(&self, world: &mut PhysicsWorld, standing: &[Standing], patches: &[Patch]) {
        for (found, patch) in standing.iter().zip(patches) {
            let ground = found.ground.and_then(|ground| world.bodies.get_mut(ground));
            let Some(ground) = ground.filter(|ground| ground.is_dynamic()) else {
                continue;
            };
            let carried = patch.normal * (found.load * self.length);
            ground.apply_impulse_at_point(-(carried + patch.impulse()), patch.point, true);
        }
    }
}

/// What a wheel does that stands on two grounds: its forces on both together, and for the
/// rest what it does on the ground that carries more of it.
fn on_both(first: WheelState, second: WheelState, second_carries_more: bool) -> WheelState {
    let (most, other) = if second_carries_more {
        (second, first)
    } else {
        (first, second)
    };
    WheelState {
        load: most.load + other.load,
        forward_force: most.forward_force + other.forward_force,
        side_force: most.side_force + other.side_force,
        grip_used: most.grip_used.max(other.grip_used),
        rolled: first.rolled,
        ..most
    }
}

/// Takes the force of the step before from a body.
fn let_go(body: &mut RigidBody) {
    body.reset_forces(false);
    body.reset_torques(false);
}

/// The force of the spring and the damper of a wheel on ground that carries its whole
/// load, in N: its load at rest, more as the spring is pressed together, less while the
/// body moves away from the ground. Never a pull.
fn load(wheel: &Wheel, touch: &Touch, patch: &Patch, moving: &Moving) -> f32 {
    let second = (touch.travel - wheel.second_from).max(0.0) * wheel.second_spring;
    let spring = wheel.rest_load + touch.travel * wheel.spring + second;
    let leaving = patch.slide(moving).dot(touch.normal);
    (spring - leaving * wheel.damper).max(0.0)
}
