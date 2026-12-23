//! The engine's fixed-step gait supplies each contact, even when several share a frame.
use super::Play;
use crate::projection::{Path, Receiver};
use std::time::Duration;
use vibe_engine::{core::PhysicsSystems, ecs::EventReader, prelude::*, Foot, Footstep};
pub(super) mod pictures;
pub(super) mod wave;

const LIMIT: usize = 6;
const LIFE: Duration = Duration::from_millis(900);

#[derive(Clone, Copy)]
struct Contact {
    point: Vec3,
    side: Vec3,
    ground: Entity,
}

#[derive(Default)]
struct Steps {
    tick: u64,
    time: Duration,
    contacts: Vec<(u64, Duration, Contact)>,
    pending: Vec<Footstep>,
    rings: Vec<Ring>,
}
vibe_engine::resource!(Steps);

struct Ring {
    entity: Entity,
    ground: Entity,
    limit: f32,
    born: Duration,
    edge: Option<Entity>,
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
struct Collected;
vibe_engine::ecs::system_group!(Collected);

pub(super) fn install(app: &mut App) {
    app.insert_resource(Steps::default());
    app.add_system_in(Phase::FixedStep, record.after(PhysicsSystems::Dim3));
    app.add_system_in(Phase::Update, collect.in_group(Collected));
    app.add_system_in(Phase::Update, super::update.after(Collected));
}

// Match a footstep to the actual position and support at its own physics tick.
fn record(world: &mut World) {
    let contact = world.get_resource::<Play>().and_then(|play| {
        let state = world.get::<CharacterState>(play.player)?;
        let ground = state.ground?;
        let point = play.feet(world);
        if !state.grounded || !play.bridge.is_support(ground) {
            return None;
        }
        let heading = state.velocity.with_y(0.0).normalize_or_zero();
        Some(Contact {
            point,
            side: heading.cross(Vec3::Y) * 0.09,
            ground,
        })
    });
    let dt = world.resource::<FixedTime>().step();
    let mut steps = world.resource_mut::<Steps>();
    steps.tick += 1;
    steps.time += dt;
    if let Some(contact) = contact {
        let sample = (steps.tick, steps.time, contact);
        steps.contacts.push(sample);
    }
}

fn collect(mut events: EventReader<Footstep>, mut steps: ResMut<Steps>) {
    steps.pending.extend(events.read().copied());
}

pub(super) fn stepped(world: &World, actor: Entity) -> bool {
    world
        .resource::<Steps>()
        .pending
        .iter()
        .any(|e| e.character == actor)
}

struct EdgeContact {
    distance: f32,
    at: Vec3,
    along: Vec3,
}
fn nearest_edge(path: &Path, p: Vec2, plane: Receiver) -> Option<EdgeContact> {
    path.0
        .iter()
        .zip(path.0.iter().cycle().skip(1))
        .filter_map(|(&a, &b)| {
            let side = b - a;
            let t = (p - a).dot(side) / side.length_squared();
            if !t.is_finite() {
                return None;
            }
            let at = a + side * t.clamp(0.0, 1.0);
            Some(EdgeContact {
                distance: at.distance(p),
                at: plane.world(at),
                along: plane.world(b) - plane.world(a),
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}
fn plant(world: &mut World, steps: &mut Steps, event: Footstep) {
    let Some(&(_, born, c)) = steps.contacts.iter().find(|(t, _, _)| *t == event.step) else {
        return;
    };
    let Some(play) = world.get_resource::<Play>() else {
        return;
    };
    if play.player != event.character || !play.bridge.is_support(c.ground) {
        return;
    }
    let plane = play.scene.receiver;
    let Some(path) = play.shadow.surfaces().next() else {
        return;
    };
    let side = if event.foot == Foot::First {
        c.side
    } else {
        -c.side
    };
    let mut p = c.point + side;
    if !path.contains(plane.local(p)) {
        p = c.point;
        if !path.contains(plane.local(p)) {
            return;
        }
    }
    let Some(hit) = nearest_edge(path, plane.local(p), plane) else {
        return;
    };
    let limit = hit
        .distance
        .min(play.scene.banks.near_lip() - p.z)
        .min(p.z - play.scene.banks.far_lip())
        .min(0.6);
    if limit <= 0.0 {
        return;
    }
    let position = plane.world(plane.local(p)) + plane.across.cross(plane.along) * 0.004;
    if steps.rings.len() == LIMIT {
        remove(world, &steps.rings.remove(0));
    }
    let entity = spawn(world, position, limit, event.seed);
    let edge = (hit.distance <= limit + 0.001).then(|| edge_glow(world, &hit));
    steps.rings.push(Ring {
        entity,
        ground: c.ground,
        born,
        limit,
        edge,
    });
}

fn spawn(world: &mut World, position: Vec3, limit: f32, seed: u64) -> Entity {
    let turn = (seed % 197) as f32 * std::f32::consts::TAU / 197.0;
    let transform = Transform::from_position(position)
        .with_rotation(Quat::from_rotation_y(turn))
        .with_scale(Vec3::splat(limit.min(0.025)));
    world.spawn((
        Name::new("Shadow footfall"),
        transform,
        GlobalTransform::from(transform),
        Mesh::asset(wave::NAME),
        super::sheen::material(true),
    ))
}

pub(super) fn draw(world: &mut World) {
    world.resource_scope::<Steps, _>(|world, mut steps| {
        let mut events = std::mem::take(&mut steps.pending);
        for event in events.drain(..) {
            plant(world, &mut steps, event);
        }
        steps.pending = events;
        steps.contacts.clear();
        let now = steps.time;
        steps.rings.retain(|ring| animate(world, ring, now));
    });
}

fn animate(world: &mut World, ring: &Ring, now: Duration) -> bool {
    let age = now.saturating_sub(ring.born);
    if age >= LIFE
        || !world
            .get_resource::<Play>()
            .is_some_and(|p| p.bridge.is_support(ring.ground))
    {
        remove(world, ring);
        return false;
    }
    let t = (age.as_secs_f32() / LIFE.as_secs_f32()).min(1.0);
    let radius = ring.limit.min(0.025) + (ring.limit - ring.limit.min(0.025)) * t * (2.0 - t);
    let mut pose = world
        .get_mut::<Transform>(ring.entity)
        .expect("foot ripple");
    // Height scales the tilt of the crest relative to its radius and levels out at its limit.
    pose.scale = Vec3::new(radius, radius * (1.0 - t).max(0.01), radius);
    if let Some(edge) = ring.edge {
        let t = age.as_secs_f32();
        let pulse = (1.0 - ((t - 0.69) / 0.17).abs()).clamp(0.0, 1.0);
        let mut sprite = world.get_mut::<Sprite>(edge).expect("edge glow");
        sprite.visible = pulse > 0.0;
        sprite.color = (Vec3::new(0.35, 0.49, 0.63) * 0.7).extend(pulse).to_array();
    }
    true
}

fn edge_glow(world: &mut World, contact: &EdgeContact) -> Entity {
    let t = Transform::from_position(contact.at + Vec3::Y * 0.015)
        .with_rotation(pictures::stroke(contact.along))
        .with_scale(Vec3::new(0.018, 0.30, 1.0));
    let sprite = Sprite {
        visible: false,
        ..pictures::edge_contact().with_pixels_per_unit(160.0)
    };
    world.spawn((t, GlobalTransform::from(t), sprite))
}

fn remove(world: &mut World, ring: &Ring) {
    world.despawn(ring.entity);
    if let Some(edge) = ring.edge {
        world.despawn(edge);
    }
}
