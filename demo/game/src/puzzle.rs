//! Pressure plates and the doors that they open, in the fixed step.

use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::physics::QueryFilter;
use vibe_engine::prelude::*;

use crate::components::{Door, Lever, PoweredDoor, PressurePlate};
use crate::power::{has_power, MissingLever};

/// How high over the top of a plate a thing still presses it, in metres. It is more than
/// the gap that a character keeps to the ground (`CharacterController::skin`).
const PRESS_HEIGHT: f32 = 0.1;

/// The part of the top of a plate that is felt, in each direction: a thing that only hangs
/// over the edge does not press it.
const FELT_PART: f32 = 0.9;

/// Finds whether something is on each plate: a thin box over the plate is moved up by
/// [`PRESS_HEIGHT`], and the first collider that it touches presses the plate. Sensors
/// and the plate itself do not.
pub(crate) fn press_plates(
    mode: Res<crate::mode::Mode>,
    physics: Res<PhysicsWorld>,
    mut plates: Query<(Entity, &mut PressurePlate, &Transform, &Collider)>,
) {
    if !mode.plays() {
        return;
    }
    for (entity, mut plate, transform, collider) in plates.iter_mut() {
        let pressed = something_on(&physics, entity, transform, collider);
        if plate.pressed != pressed {
            plate.pressed = pressed;
        }
    }
}

/// Whether a collider other than the plate is on its top.
fn something_on(
    physics: &PhysicsWorld,
    plate: Entity,
    transform: &Transform,
    collider: &Collider,
) -> bool {
    let ColliderShape::Box { half_extents } = &collider.shape else {
        return false;
    };
    let half = *half_extents * transform.scale;
    let felt = ColliderShape::Box {
        half_extents: Vec3::new(half.x * FELT_PART, 0.005, half.z * FELT_PART),
    };
    let up = transform.rotation * Vec3::Y;
    // Just over the top, so that the plate and the ground under it are not touched.
    let start = transform.position + up * (half.y + 0.01);
    let filter = QueryFilter::new().excluding(plate).without_sensors();
    let hit = physics.shape_cast(&felt, start, transform.rotation, up, PRESS_HEIGHT, &filter);
    hit.is_some()
}

/// Opens a door only when all its plates and any power supply agree.
pub(crate) fn move_doors(
    mode: Res<crate::mode::Mode>,
    time: Res<Time>,
    plates: Query<&PressurePlate>,
    levers: Query<&Lever>,
    warned: Query<&MissingLever>,
    mut commands: Commands,
    mut doors: Query<(Entity, &mut Door, &mut Transform, Option<&PoweredDoor>)>,
) {
    if !mode.plays() {
        return;
    }
    let step = time.delta_secs();
    for (entity, mut door, mut transform, power) in doors.iter_mut() {
        let closed = *door.closed_at.get_or_insert(transform.position);
        let mine = plates.iter().filter(|plate| plate.door.entity() == entity);
        let (count, pressed) = mine.fold((0, 0), |(count, pressed), plate| {
            (count + 1, pressed + usize::from(plate.pressed))
        });
        let enabled = match power {
            Some(power) => has_power(
                entity,
                power.lever.entity(),
                &levers,
                &warned,
                &mut commands,
            ),
            None => count > 0,
        };
        let wanted = enabled && pressed == count;
        let target = if wanted {
            closed + door.open_offset
        } else {
            closed
        };
        let to_target = target - transform.position;
        let moved = to_target.clamp_length_max(door.speed * step);
        if moved != Vec3::ZERO {
            transform.position += moved;
        }
        let length = door.open_offset.length();
        let open = if length > 0.0 {
            ((transform.position - closed).length() / length).min(1.0)
        } else {
            0.0
        };
        if door.open != open {
            door.open = open;
        }
    }
}
