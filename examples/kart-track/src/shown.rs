//! What is drawn of the kart: a grey box on four wheels, or the kart of a kit of parts where
//! there is one.
//!
//! The body that drives keeps its nose along its way. In a drift the box is drawn with its
//! nose turned into the bend, and its front wheels turned back along the way of the kart:
//! the tail that steps out is for the eye.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::Path;

use uuid::Uuid;
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::{Pose, StepPoses};
use vibe_engine::ecs::{Commands, Entity, Query, Res, ResMut, Without};
use vibe_engine::physics::{VehicleDrive, VehicleState, Wheel};
use vibe_engine::prelude::*;
use vibe_engine::scene::{derived_id, EntityIdMap, SceneSpawner};

use crate::game::Kart;
use crate::kart::{self, TYRE};
use crate::kit::{self, Kit};

/// The size of the box, in metres: across, up and along.
const BODY: Vec3 = Vec3::new(1.1, 0.42, 1.92);
/// How high the middle of the box is over the ground at rest, in metres.
const BODY_HEIGHT: f32 = 0.52;
/// How wide a tyre is, in metres.
const TYRE_WIDTH: f32 = 0.3;

/// Whether the kart is drawn as the grey box on four wheels: when there is no kit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grey(pub bool);
resource!(Grey);

/// A part of the kart that is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The box.
    Body,
    /// The wheel with this number: front left, front right, rear left, rear right.
    Wheel(usize),
}
component!(Shown);

/// Makes the grey parts that are drawn when there is no kit.
pub fn spawn(commands: &mut Commands) {
    let grey = |grey: f32| Material::color(Vec4::new(grey, grey, grey, 1.0));
    commands.spawn((
        Name::new("Kart body"),
        Shown::Body,
        Transform::default(),
        Mesh::cube(),
        grey(0.55),
    ));
    let tyre = PrimitiveType::Cylinder {
        radius: TYRE,
        height: TYRE_WIDTH,
    };
    for wheel in 0..4 {
        commands.spawn((
            Name::new("Kart wheel"),
            Shown::Wheel(wheel),
            Transform::default(),
            Mesh::primitive(tyre.clone()),
            grey(0.12),
        ));
    }
}

/// Which way the nose of the box points: that of the kart, turned by the drift.
#[must_use]
pub fn turn(kart: &Kart, body: Quat) -> Quat {
    body * Quat::from_rotation_y(kart.driver.shown_slip)
}

/// Where the body of the kart is in the picture, and how it is turned.
///
/// The engine draws a body between its two last steps, so that it moves in every picture of
/// a display that draws more pictures than the physics steps. The `Transform` of the body is
/// its pose after the last step: what follows the body in the picture and is not under it
/// takes this pose, or it stands still in the pictures without a step and jumps in the
/// others.
#[must_use]
pub fn drawn(poses: &StepPoses, fixed: &FixedTime, kart: Entity, transform: &Transform) -> Pose {
    let drawn = poses.drawn(kart, transform, fixed.interpolation());
    drawn.unwrap_or(Pose::of(transform))
}

/// Puts the parts where the kart is.
pub fn follow(
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    karts: Query<(
        Entity,
        &Kart,
        &Transform,
        &VehicleDrive,
        Option<&VehicleState>,
    )>,
    mut parts: Query<(&Shown, &mut Transform), Without<Kart>>,
) {
    let Some((entity, kart, transform, drive, state)) = karts.iter().next() else {
        return;
    };
    let body = drawn(&poses, &fixed, entity, transform);
    let turn = turn(kart, body.rotation);
    let tune = kart::tune();
    for (part, mut shown) in &mut parts {
        match *part {
            Shown::Body => {
                shown.position = body.position + turn * (Vec3::Y * BODY_HEIGHT);
                shown.rotation = turn;
                shown.scale = BODY;
            }
            Shown::Wheel(wheel) => {
                let travel = state
                    .and_then(|state| state.wheels.get(wheel))
                    .map_or(0.0, |wheel| wheel.travel);
                let steer = drive.wheels.get(wheel).map_or(0.0, |wheel| wheel.steer);
                // A front wheel rolls along the way of the kart, not along the nose that
                // is shown.
                let against = if wheel < 2 {
                    kart.driver.shown_slip
                } else {
                    0.0
                };
                let centre = tune.wheels[wheel].centre + Vec3::Y * travel;
                shown.position = body.position + turn * centre;
                shown.rotation = turn
                    * Quat::from_rotation_y(steer - against)
                    * Quat::from_rotation_z(FRAC_PI_2);
            }
        }
    }
}

/// The kit of the kart, of which the newest version is taken, and which tier of it, when
/// the environment names none.
const KIT: (&str, &str) = ("candidate", "mid");

/// A wheel of the kit.
#[derive(Debug, Clone, Copy)]
struct KitWheel {
    entity: Entity,
    /// Its pivot, its turn at rest and the axis that it rolls about, as the kit has them.
    pivot: Vec3,
    rest: Quat,
    axis: Vec3,
    /// How far it has rolled, in radians.
    rolled: f32,
}

/// The kart of a kit that is drawn in the place of the grey box.
#[derive(Debug, Clone)]
pub struct ShownKit {
    /// The entity of the kit: every part is under it.
    root: Entity,
    /// Its wheels in the order of the wheels of the kart, where the kit has one there.
    wheels: [Option<KitWheel>; 4],
}
resource!(ShownKit);

/// Why there is no kart of a kit.
#[derive(Debug)]
pub enum NoKit {
    /// The environment names no folder of kits.
    NotAsked,
    /// The list of the parts cannot be read, or is not one.
    List(String),
    /// The engine did not place the scene of the kit.
    Scene(String),
}

/// Reads the list of the parts of the kit that is asked for, and gives it with the folder of
/// its tier inside the folder of the kits.
fn listed(folder: &Path) -> Result<(Kit, String), NoKit> {
    let named = |variable: &str| std::env::var(variable).ok();
    let kit = named("KART_KIT").or_else(|| kit::newest(folder, KIT.0));
    let kit = kit.ok_or_else(|| NoKit::List(format!("no kit {}-<number>", KIT.0)))?;
    let tier = format!("{kit}/{}", named("KART_KIT_TIER").unwrap_or(KIT.1.into()));
    let list = folder.join(&tier).join("parts.json");
    let text = std::fs::read_to_string(&list)
        .map_err(|error| NoKit::List(format!("{}: {error}", list.display())))?;
    let kit = Kit::read(&text).map_err(|error| NoKit::List(error.to_string()))?;
    if let Some(part) = kit.parts.first() {
        let file = folder.join(&tier).join(&part.file);
        if !kit::is_model(&file) {
            let why = "is not a model; without Git LFS it is a pointer, see games/README.md";
            return Err(NoKit::List(format!("{} {why}", file.display())));
        }
    }
    Ok((kit, tier))
}

/// Places the kart of the kit that the environment names: `KART_KITS` is the folder of the
/// unpacked kits, `KART_KIT` the kit in it and `KART_KIT_TIER` its tier.
///
/// # Errors
///
/// When no folder is named, when the list of the parts is missing or wrong, and when the
/// engine does not place its scene.
pub fn place_kit(app: &mut App) -> Result<(), NoKit> {
    let folder = kit::folder().ok_or(NoKit::NotAsked)?;
    let (kit, tier) = listed(&folder)?;
    let placed = kit.scene(&tier);
    app.insert_resource(AssetRoot::new(&folder));
    let instance = Uuid::new_v4();
    SceneSpawner::spawn_instance(
        app.world_mut(),
        &placed.scene,
        instance,
        Transform::default(),
    )
    .map_err(|error| NoKit::Scene(error.to_string()))?;
    let ids = app.world().resource::<EntityIdMap>();
    let entity = |id: Uuid| ids.get_entity(derived_id(instance, &[id]));
    let root = entity(placed.root).ok_or_else(|| NoKit::Scene("no entity of the kit".into()))?;
    let tune = kart::tune();
    let mut wheels = [None; 4];
    for part in &kit.parts {
        let Some((is_front, is_left)) = part.wheel() else {
            continue;
        };
        // The kart has its nose along -Z and its right side along +X.
        let is_here =
            |wheel: &Wheel| (wheel.centre.z < 0.0) == is_front && (wheel.centre.x < 0.0) == is_left;
        let Some(wheel) = tune.wheels.iter().position(is_here) else {
            continue;
        };
        let placed = placed.parts.get(&part.name).copied().and_then(entity);
        wheels[wheel] = placed.map(|entity| KitWheel {
            entity,
            pivot: part.pivot,
            rest: part.rotation,
            axis: part.axis,
            rolled: 0.0,
        });
    }
    log::info!(
        "the kart is the kit {tier}, with {} wheels",
        wheels.iter().flatten().count()
    );
    app.insert_resource(ShownKit { root, wheels });
    app.add_system(follow_with_kit);
    Ok(())
}

/// Puts the kit where the kart is, and turns its wheels.
fn follow_with_kit(
    time: Res<Time>,
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    mut kit: ResMut<ShownKit>,
    karts: Query<(
        Entity,
        &Kart,
        &Transform,
        &VehicleDrive,
        Option<&VehicleState>,
    )>,
    mut parts: Query<&mut Transform, Without<Kart>>,
) {
    let Some((entity, kart, transform, drive, state)) = karts.iter().next() else {
        return;
    };
    // Where the kart is drawn between two steps, not where its last step left it.
    let body = drawn(&poses, &fixed, entity, transform);
    if let Some(mut root) = parts.get_mut(kit.root) {
        root.position = body.position;
        root.rotation = turn(kart, body.rotation) * Quat::from_rotation_y(PI);
    }
    for (index, wheel) in kit.wheels.iter_mut().enumerate() {
        let Some(wheel) = wheel else { continue };
        let state = state.and_then(|state| state.wheels.get(index));
        let (travel, speed) = state.map_or((0.0, 0.0), |state| (state.travel, state.speed));
        wheel.rolled = (wheel.rolled + speed / TYRE * time.delta_secs()) % TAU;
        let steer = drive.wheels.get(index).map_or(0.0, |wheel| wheel.steer);
        let against = if index < 2 {
            kart.driver.shown_slip
        } else {
            0.0
        };
        let Some(mut part) = parts.get_mut(wheel.entity) else {
            continue;
        };
        part.position = wheel.pivot + Vec3::Y * travel;
        // It steers about Y first, then rolls about its own axis.
        let roll = wheel.axis.try_normalize().map_or(Quat::IDENTITY, |axis| {
            Quat::from_axis_angle(axis, wheel.rolled)
        });
        part.rotation = Quat::from_rotation_y(steer - against) * roll * wheel.rest;
    }
}
