//! Geometry and timing of the authored colliders, including their scale.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub fn size(self) -> Vec3 {
        self.max - self.min
    }
}

pub(super) fn bounds(run: &mut Run, name: &str) -> Bounds {
    let collider = component::<Collider>(run, name);
    let global = component::<GlobalTransform>(run, name);
    let (scale, rotation, centre) = global.matrix().to_scale_rotation_translation();
    let ColliderShape::Box { half_extents } = collider.shape else {
        panic!("{name} needs a box collider");
    };
    assert!(!collider.sensor, "{name} needs a solid collider");
    assert!(rotation.abs_diff_eq(Quat::IDENTITY, 0.001), "{name}");
    let half = half_extents * scale;
    assert!(half.min_element() > 0.0, "{name}");
    Bounds {
        min: centre - half,
        max: centre + half,
    }
}

pub(super) struct Reach {
    pub radius: f32,
    pub standing: f32,
    pub highest: f32,
    pub stride: f32,
}

pub(super) fn reach(run: &mut Run) -> Reach {
    let controller = component::<CharacterController>(run, "Player");
    let player = component::<Player>(run, "Player");
    let capsule = component::<Collider>(run, "Player");
    let ColliderShape::Capsule {
        half_height,
        radius,
    } = capsule.shape
    else {
        panic!("the player needs a capsule");
    };
    assert_eq!(
        component::<GlobalTransform>(run, "Player").scale(),
        Vec3::ONE
    );
    assert!(!capsule.sensor);
    // The full diagonal also covers a box turned onto a corner. Include the
    // plate height in case a player starts a jump on that higher surface.
    let diagonal = BOXES.map(|name| bounds(run, name).size().length());
    let top = PLATES.map(|name| bounds(run, name).max.y);
    let raised = diagonal[0].max(diagonal[1]) + top[0].max(top[1]);
    let highest = raised + controller.jump_height.max(controller.max_step_height) + controller.skin;
    Reach {
        radius,
        standing: half_height + radius + controller.skin,
        highest,
        stride: player.walk_speed * step(run),
    }
}

fn count<T: Component>(run: &mut Run) -> usize {
    let world = run.app.world_mut();
    world.query::<&T>().iter(world).count()
}

#[test]
fn req_demo_015_gate_has_two_plates_and_two_separate_pickups() {
    let mut run = Run::archive();
    let gate = run.entity("Gate");
    let gameplay = run.entity("Gameplay");
    let door = bounds(&mut run, "Gate");
    let entrance = run.position("Player");
    let lever = component::<GlobalTransform>(&mut run, "Lever").position();
    let world = run.app.world_mut();
    let between = world
        .query::<(&Door, &GlobalTransform)>()
        .iter(world)
        .filter(|(_, t)| t.position().z < entrance.z && t.position().z > lever.z)
        .count();
    assert_eq!(between, 1);
    assert_eq!(count::<PressurePlate>(&mut run), 2);
    assert!(count::<Pickup>(&mut run) >= 2);
    assert_eq!(
        component::<RigidBodyType>(&mut run, "Gate"),
        RigidBodyType::KinematicPositionBased
    );
    for name in ["Gate", PLATES[0], PLATES[1], BOXES[0], BOXES[1]] {
        assert_eq!(component::<Parent>(&mut run, name).0, gameplay, "{name}");
    }
    for plate in PLATES {
        let surface = bounds(&mut run, plate);
        assert!(surface.min.z > door.max.z && surface.max.z < entrance.z);
        let link = component::<PressurePlate>(&mut run, plate);
        assert_eq!(link.door.entity(), gate);
        assert!(!link.pressed);
        for name in BOXES {
            let item = bounds(&mut run, name);
            component::<Pickup>(&mut run, name);
            assert_eq!(
                component::<RigidBodyType>(&mut run, name),
                RigidBodyType::Dynamic
            );
            assert!(item.min.z > door.max.z && item.max.z < entrance.z);
            assert!(item.min.z > surface.max.z, "{name} starts clear of {plate}");
        }
    }
    let player = component::<Player>(&mut run, "Player");
    assert!(lever.z + player.reach < door.min.z);
    assert_eq!(run.gate_open(), 0.0);
}

fn wall(run: &mut Run, name: &str, high: f32) -> Bounds {
    let section = bounds(run, name);
    assert!(section.min.y <= 0.0 && section.max.y > high, "{name}");
    assert_eq!(component::<RigidBodyType>(run, name), RigidBodyType::Static);
    section
}

/// Each join has overlapping projections on both horizontal axes. With the
/// vertical checks in wall(), no corner can be slipped through or jumped.
fn joins(first: Bounds, second: Bounds) {
    let overlap = first.max.min(second.max) - first.min.max(second.min);
    assert!(overlap.x >= 0.0 && overlap.z >= 0.0, "wall gap {overlap:?}");
}

#[test]
fn req_demo_015_the_rising_gate_seals_the_only_passage() {
    let mut run = Run::archive();
    let reach = reach(&mut run);
    let gate = bounds(&mut run, "Gate");
    let offset = component::<Door>(&mut run, "Gate").open_offset;
    assert_eq!((offset.x, offset.z), (0.0, 0.0));
    // Downward translation keeps both side joins and the bottom below the
    // floor for the whole travel. Only the gap above its top can open.
    assert!(gate.min.y <= 0.0 && gate.max.y + offset.y <= 0.0);
    assert!(gate.max.y > reach.highest);
    assert!(gate.size().x > 2.0 * reach.radius);
    let lintel = bounds(&mut run, "GateLintel");
    assert!(lintel.max.y > reach.highest);
    assert!(lintel.min.x <= gate.min.x && lintel.max.x >= gate.max.x);
    assert!(lintel.min.y <= gate.max.y && lintel.min.y > 2.0 * reach.standing);
    joins(gate, lintel);
    let back = wall(&mut run, "WallBack", reach.highest);
    let entry = run.position("Player");
    assert!(entry.z < back.min.z && entry.z > gate.max.z);
    for (side, outer, inner, sign) in [
        ("WallLeft", "PuzzleLeft", "GateLeft", -1.0),
        ("WallRight", "PuzzleRight", "GateRight", 1.0),
    ] {
        let side = wall(&mut run, side, reach.highest);
        let outer = wall(&mut run, outer, reach.highest);
        let inner = wall(&mut run, inner, reach.highest);
        assert!((side.min.x - entry.x) * sign > 0.0);
        assert!((outer.min.x - entry.x) * sign > 0.0);
        joins(back, side);
        joins(side, outer);
        joins(outer, inner);
        joins(inner, gate);
        joins(inner, lintel);
    }
}

#[test]
fn req_demo_015_gate_blocks_before_the_fastest_possible_arrival() {
    let mut run = Run::archive();
    let reach = reach(&mut run);
    let gate = bounds(&mut run, "Gate");
    let door = component::<Door>(&mut run, "Gate");
    let rise = door.speed * step(&run);
    assert!(rise > 0.0 && reach.stride > 0.0);
    let open_top = gate.max.y + door.open_offset.y;
    assert!(open_top < reach.highest && reach.highest < gate.max.y);
    // Step s still sees both plates pressed. Step s+1 is the first rise.
    // Equality is still clear, hence floor + 1 for the first blocked step.
    let blocked = ((reach.highest - open_top) / rise).floor() + 1.0;
    for name in PLATES {
        let plate = bounds(&mut run, name);
        // Grant contact anywhere on the full plate (larger than the felt
        // area), with a radius overhanging at each end of the journey.
        // Ignore sideways travel. Even a jump has at most one stride per
        // step. The first stride can be taken in s itself.
        let distance = plate.min.z - gate.max.z - 2.0 * reach.radius;
        let earliest = (distance / reach.stride).ceil() - 1.0;
        assert!(
            earliest > blocked,
            "{name}: touch s+{earliest}, blocked s+{blocked}"
        );
    }
}
