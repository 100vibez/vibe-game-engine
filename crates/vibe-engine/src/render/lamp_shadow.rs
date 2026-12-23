//! Per-lamp membership for shadow casts (REQ-RND-090).
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::extraction::CollectedLights;
use serde::{Deserialize, Serialize};
use vibe_core::{
    ecs::{Active, Entity, World, WorldQuery},
    Children,
};
use vibe_renderer::{LampUniform, PointLight, SpotLight};
use vibe_scene::{ComponentRegistry, ComponentType, EntityRef, FieldKind};

/// This entity and its descendants do not cast a shadow from the named lamp.
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub struct ExcludeFromLampShadow {
    /// Point or spot lamp to exclude. An empty field leaves all shadows enabled.
    pub lamp: Option<EntityRef>,
}
vibe_core::component!(ExcludeFromLampShadow);

impl ExcludeFromLampShadow {
    pub(crate) fn register(registry: &mut ComponentRegistry) {
        let name = "ExcludeFromLampShadow";
        registry.register::<Self>(name);
        registry.describe(ComponentType::of::<Self>(name).field("lamp", FieldKind::Entity));
    }
}

/// Gather current subtrees once, before the views assign their layers to lamps.
pub(super) fn collect(world: &mut World) -> HashMap<Entity, Arc<HashSet<Entity>>> {
    if !world.contains_resource::<CasterQuery>() {
        let query = world.query_filtered::<(Entity, &ExcludeFromLampShadow), Active>();
        world.insert_resource(CasterQuery(query));
    }
    world.resource_scope(|world, mut query: vibe_core::ecs::Mut<CasterQuery>| {
        collect_marks(world, &mut query.0)
    })
}

type Marks = WorldQuery<(Entity, &'static ExcludeFromLampShadow), Active>;
struct CasterQuery(Marks);
vibe_core::resource!(CasterQuery);

fn collect_marks(world: &World, marks: &mut Marks) -> HashMap<Entity, Arc<HashSet<Entity>>> {
    let mut sets = HashMap::<_, Arc<HashSet<_>>>::new();
    let mut pending = Vec::new();
    for (root, mark) in marks.iter(world) {
        let Some(lamp) = mark.lamp.map(|reference| reference.entity()) else {
            continue;
        };
        if !world.is_active(lamp) || !casts_shadows(world, lamp) {
            continue;
        }
        let set = Arc::make_mut(sets.entry(lamp).or_default());
        add_branch(world, root, set, &mut pending);
    }
    sets
}

fn add_branch(world: &World, root: Entity, set: &mut HashSet<Entity>, pending: &mut Vec<Entity>) {
    pending.push(root);
    while let Some(entity) = pending.pop() {
        if !world.is_active(entity) || !set.insert(entity) {
            continue;
        }
        if let Some(children) = world.get::<Children>(entity) {
            pending.extend(children.iter().copied());
        }
    }
}

fn casts_shadows(world: &World, lamp: Entity) -> bool {
    world
        .get::<PointLight>(lamp)
        .is_some_and(|p| p.cast_shadows)
        || world.get::<SpotLight>(lamp).is_some_and(|s| s.cast_shadows)
}

struct ShadowWorld(u64);
vibe_core::resource!(ShadowWorld);

pub(super) fn world_key(world: &mut World) -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    if !world.contains_resource::<ShadowWorld>() {
        world.insert_resource(ShadowWorld(NEXT.fetch_add(1, Ordering::Relaxed)));
    }
    world.resource::<ShadowWorld>().0
}

impl CollectedLights {
    fn assigned_layers<'a>(
        &'a self,
        lamps: &'a [LampUniform],
    ) -> impl Iterator<Item = (Entity, bool, std::ops::Range<usize>)> + 'a {
        self.lamp_entities
            .iter()
            .zip(lamps)
            .filter_map(|(&(entity, spot), uniform)| {
                // Zero means no allocation; the first assigned layer is stored one-based.
                let first = (uniform.color[3] as usize).checked_sub(1)?;
                Some((entity, spot, first..first + if spot { 1 } else { 6 }))
            })
    }

    pub(in crate::render) fn owners_by_layer(
        &self,
        lamps: &[LampUniform],
        layers: usize,
    ) -> Vec<Option<(Entity, bool, usize)>> {
        let mut owners = vec![None; layers];
        for (entity, spot, range) in self.assigned_layers(lamps) {
            for (face, owner) in owners[range].iter_mut().enumerate() {
                *owner = Some((entity, spot, face));
            }
        }
        owners
    }

    /// The sets of casters that the rays of the probes pass on their way to a lamp. Each lamp
    /// gets the number of its set (`LampUniform::cone`).
    pub(in crate::render) fn exclude_in_probes(
        &self,
        lamps: &mut [LampUniform],
    ) -> Vec<Arc<HashSet<Entity>>> {
        let mut sets = Vec::new();
        if self.exclusions.is_empty() {
            return sets;
        }
        for ((entity, _), lamp) in self.lamp_entities.iter().zip(lamps) {
            if let Some(set) = self.exclusions.get(entity) {
                sets.push(Arc::clone(set));
                lamp.cone[3] = sets.len() as f32;
            }
        }
        sets
    }

    /// Map stable lamp handles to this view's assigned shadow layers.
    pub(in crate::render) fn excluded_by_layer(
        &self,
        lamps: &[LampUniform],
        layers: usize,
    ) -> Vec<Option<Arc<HashSet<Entity>>>> {
        if self.exclusions.is_empty() {
            return Vec::new();
        }
        let mut result = vec![None; layers];
        for (entity, _, range) in self.assigned_layers(lamps) {
            if let Some(set) = self.exclusions.get(&entity) {
                result[range].fill(Some(Arc::clone(set)));
            }
        }
        result
    }
}

#[cfg(test)]
mod tests;
