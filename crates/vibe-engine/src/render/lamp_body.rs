//! Which glowing body is the bulb or the glass of a lamp (REQ-RND-102, ADR-0181).
//!
//! A lamp and its glowing body are one light. The probes count the lamp, so they leave out
//! the glow of its body. What the author says holds. Without a word, the scene tree decides,
//! and where that says nothing, nearness.

use std::collections::{HashMap, HashSet};

use glam::{Mat4, Vec3};
use vibe_core::ecs::Entity;

mod memory;
mod world;

pub(crate) use memory::LampBodies;
pub use world::GlowOfLamp;
pub(crate) use world::{read, Glow};

/// How far a lamp may be from the surface of its body, unless the lamp itself is larger.
/// Chosen from the scenes of the demo, where it is at most 0.3 m (ADR-0181).
const NEAR: f32 = 0.3;
/// The longest side that a body found by nearness may have, unless the lamp is larger.
const SMALL: f32 = 0.6;

/// What the author says about a glowing body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// It is the body of this lamp.
    BodyOf(Entity),
    /// It is a light of its own.
    OwnLight,
}

/// A glowing body.
#[derive(Clone, Debug)]
pub(crate) struct Body {
    pub entity: Entity,
    pub to_world: Mat4,
    /// The box around it, before `to_world`.
    pub low: Vec3,
    pub high: Vec3,
}

/// A lamp, also one that is off.
#[derive(Clone, Debug)]
pub(crate) struct Lamp {
    pub entity: Entity,
    /// Whether it gives light now.
    pub lit: bool,
    /// The entities above it and below it, and those beside it if no other lamp is.
    pub family: Vec<Entity>,
    pub place: Vec3,
    pub radius: f32,
}

/// Why a glowing body belongs to a lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The author named the lamp ([`GlowOfLamp`]).
    Author,
    /// The scene tree has them together.
    Tree,
    /// The body is small and the lamp is near its surface.
    Nearness,
}

impl Body {
    /// How far a place is from the box of the body.
    fn distance(&self, place: Vec3) -> f32 {
        let inside = self.to_world.inverse().transform_point3(place);
        let nearest = inside.clamp(self.low, self.high);
        self.to_world.transform_point3(nearest).distance(place)
    }

    /// How far a lamp is from its surface, if it is near enough to be its lamp.
    ///
    /// In the tree, a large body may have its lamp farther away than a small one, but a screen
    /// at the other end of a room is no body of the room's lamp.
    fn reaches(&self, lamp: &Lamp, why: Why) -> Option<f32> {
        let near = NEAR.max(lamp.radius);
        let limit = match why {
            Why::Tree if lamp.family.contains(&self.entity) => near.max(self.length()),
            Why::Nearness if self.length() <= SMALL.max(4.0 * lamp.radius) => near,
            _ => return None,
        };
        let distance = self.distance(lamp.place);
        (distance <= limit).then_some(distance)
    }

    /// The longest side of its box.
    fn length(&self) -> f32 {
        let size = self.high - self.low;
        let sides = [Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z];
        let sides = sides.map(|side| self.to_world.transform_vector3(side).length());
        sides.into_iter().fold(0.0, f32::max)
    }
}

/// The lamp of each glowing body that has one, and why.
pub(crate) type Pairs = HashMap<Entity, (Entity, Why)>;

/// The glowing bodies that belong to a lamp, and why. The others are lights of their own.
///
/// A lamp takes one body by itself, the nearest one, and none if the author gave it one.
/// `decided` has the pairs that hold already, and `is_new` says of the others which may be
/// looked at: two that were there before are not judged again because one of them moved.
pub(crate) fn bodies_of_lamps(
    (bodies, lamps): (&[Body], &[Lamp]),
    said: &HashMap<Entity, Said>,
    decided: &Pairs,
    is_new: impl Fn(Entity) -> bool,
) -> Pairs {
    let is_lamp = |entity: &Entity| lamps.iter().any(|lamp| lamp.entity == *entity);
    let mut found = Pairs::new();
    for body in bodies {
        let pair = match said.get(&body.entity) {
            Some(Said::BodyOf(lamp)) => Some((*lamp, Why::Author)),
            Some(Said::OwnLight) => None,
            None => decided.get(&body.entity).copied(),
        };
        if let Some(pair) = pair.filter(|(lamp, _)| is_lamp(lamp)) {
            found.insert(body.entity, pair);
        }
    }
    // Where the author gave a lamp a body, one that it took by itself is free again.
    let by_author = found.values().filter(|(_, why)| *why == Why::Author);
    let given: HashSet<Entity> = by_author.map(|(lamp, _)| *lamp).collect();
    found.retain(|_, (lamp, why)| *why == Why::Author || !given.contains(lamp));
    let mut taken: HashSet<Entity> = found.values().map(|(lamp, _)| *lamp).collect();
    for why in [Why::Tree, Why::Nearness] {
        let mut pairs = Vec::new();
        for body in bodies
            .iter()
            .filter(|body| !said.contains_key(&body.entity))
        {
            let new = is_new(body.entity);
            let lamps = lamps.iter().filter(|lamp| new || is_new(lamp.entity));
            pairs.extend(lamps.filter_map(|lamp| {
                let distance = body.reaches(lamp, why)?;
                Some((distance, body.entity, lamp.entity))
            }));
        }
        // Equal distances go by the entity, so that the answer is always the same.
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        for (_, body, lamp) in pairs {
            if !found.contains_key(&body) && taken.insert(lamp) {
                found.insert(body, (lamp, why));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
