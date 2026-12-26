//! What the world says about lamps and glowing bodies.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use vibe_core::ecs::{Component, Entity, With, World};
use vibe_core::{Children, Parent, Transform};
use vibe_renderer::{PointLight, SpotLight};
use vibe_scene::{ComponentRegistry, ComponentType, EntityRef, FieldKind};

use super::{Lamp, Said};
use crate::render::extraction::world_transform;

/// Says whose light the glow of this entity is, for the light that bounces.
///
/// A lamp and its glowing bulb are one light. The engine finds the bulb of a lamp by itself,
/// from the scene tree and from nearness, and counts the lamp. This component is for the
/// cases that it gets wrong.
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub struct GlowOfLamp {
    /// The lamp whose bulb or glass this is. An empty field makes the glow a light of its own.
    pub lamp: Option<EntityRef>,
}
vibe_core::component!(GlowOfLamp);

impl GlowOfLamp {
    pub(crate) fn register(registry: &mut ComponentRegistry) {
        let name = "GlowOfLamp";
        registry.register::<Self>(name);
        registry.describe(ComponentType::of::<Self>(name).field("lamp", FieldKind::Entity));
    }
}

/// The lamps of a frame, and what the author says about glowing bodies.
#[derive(Default)]
pub(crate) struct Glow {
    pub lamps: Vec<Lamp>,
    pub said: HashMap<Entity, Said>,
}

/// Reads the lamps, also those that are off, and the words of the author.
pub(crate) fn read(world: &mut World) -> Glow {
    let points = lamps_of(world, |lamp: &PointLight| {
        let lit = is_lit(lamp.intensity, lamp.range, lamp.color.max_element());
        (lit, lamp.radius)
    });
    let spots = lamps_of(world, |lamp: &SpotLight| {
        let lit = is_lit(lamp.intensity, lamp.range, lamp.color.max_element());
        (lit, lamp.radius)
    });
    let mut lamps = points;
    lamps.extend(spots);
    lamps.sort_by_key(|lamp| lamp.entity);
    // An entity that is both kinds is one lamp, lit if one of them is.
    lamps.dedup_by(|second, first| {
        let same = second.entity == first.entity;
        if same {
            first.lit |= second.lit;
            first.radius = first.radius.max(second.radius);
        }
        same
    });
    let mut beside = HashMap::<Entity, u32>::new();
    for lamp in &lamps {
        if let Some(parent) = world.get::<Parent>(lamp.entity) {
            *beside.entry(parent.0).or_default() += 1;
        }
    }
    for lamp in &mut lamps {
        lamp.family = family(world, lamp.entity, &beside);
    }
    let mut marks = world.query::<(Entity, &GlowOfLamp)>();
    let said = marks.iter(world).map(|(entity, mark)| {
        let lamp = mark.lamp.map(|reference| reference.entity());
        (entity, lamp.map_or(Said::OwnLight, Said::BodyOf))
    });
    let said = said.collect();
    Glow { lamps, said }
}

fn is_lit(intensity: f32, range: f32, brightest: f32) -> bool {
    intensity > 0.0 && range > 0.0 && brightest > 0.0
}

fn lamps_of<L: Component>(world: &mut World, about: impl Fn(&L) -> (bool, f32)) -> Vec<Lamp> {
    let mut query = world.query_filtered::<(Entity, &L), With<Transform>>();
    let lamps = query.iter(world).map(|(entity, lamp)| {
        let (lit, radius) = about(lamp);
        Lamp {
            entity,
            lit: lit && world.is_active(entity),
            family: Vec::new(),
            place: world_transform(world, entity).w_axis.truncate(),
            radius,
        }
    });
    lamps.collect()
}

/// The entities above a lamp and below it, and those beside it if it is the only lamp there.
fn family(world: &World, lamp: Entity, beside: &HashMap<Entity, u32>) -> Vec<Entity> {
    let mut family = Vec::new();
    let children = |of: Entity| {
        world
            .get::<Children>(of)
            .into_iter()
            .flat_map(Children::iter)
    };
    let parent = world.get::<Parent>(lamp).map(|parent| parent.0);
    if let Some(parent) = parent.filter(|parent| beside.get(parent) == Some(&1)) {
        family.extend(children(parent).copied().filter(|other| *other != lamp));
    }
    let mut above = parent;
    while let Some(entity) = above {
        family.push(entity);
        above = world.get::<Parent>(entity).map(|parent| parent.0);
    }
    let mut below: Vec<Entity> = children(lamp).copied().collect();
    while let Some(entity) = below.pop() {
        family.push(entity);
        below.extend(children(entity).copied());
    }
    family
}
