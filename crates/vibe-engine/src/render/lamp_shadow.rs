//! Per-lamp membership for raster shadow draws (REQ-RND-090).
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glam::Vec3;
use serde::{Deserialize, Serialize};
use vibe_core::{
    ecs::{Active, Entity, World, WorldQuery},
    Children,
};
use vibe_renderer::{AmbientLight, DirectionalLight, LampUniform, PointLight, SpotLight};
use vibe_scene::{ComponentRegistry, ComponentType, EntityRef, FieldKind};

/// This entity and its descendants do not cast a raster shadow from the named lamp.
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

/// Light data collected from the world, with positions and directions in world
/// space.
pub(crate) struct CollectedLights {
    pub ambient: Option<AmbientLight>,
    pub directional: Vec<DirectionalLight>,
    pub point: Vec<(Vec3, PointLight)>,
    pub spot: Vec<(Vec3, SpotLight)>,
    pub exclusions: HashMap<Entity, Arc<HashSet<Entity>>>,
    pub lamp_entities: Vec<(Entity, bool)>,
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

impl CollectedLights {
    pub(super) fn prepare_shadow_layers(
        &self,
        resources: &mut vibe_renderer::pass::PassResources,
        lamps: &mut [LampUniform],
        camera: &super::extraction::CameraData,
    ) {
        // Orthographic lamps are ranked by distance from the line of sight.
        let parallel = (camera.projection.w_axis.w != 0.0).then(|| camera.view.row(2).truncate());
        resources.local_shadow_matrices = vibe_renderer::local_shadows::assign_local_shadows(
            lamps,
            &self.point,
            &self.spot,
            camera.position,
            parallel,
        );
        resources.local_shadow_exclusions =
            self.excluded_by_layer(lamps, resources.local_shadow_matrices.len());
    }

    /// Map stable lamp handles to this view's assigned shadow layers.
    fn excluded_by_layer(
        &self,
        lamps: &[LampUniform],
        layers: usize,
    ) -> Vec<Option<Arc<HashSet<Entity>>>> {
        if self.exclusions.is_empty() {
            return Vec::new();
        }
        let mut result = vec![None; layers];
        for ((entity, spot), uniform) in self.lamp_entities.iter().zip(lamps) {
            let Some(set) = self.exclusions.get(entity) else {
                continue;
            };
            // Zero means no allocation; the first assigned layer is stored one-based.
            let Some(first) = (uniform.color[3] as usize).checked_sub(1) else {
                continue;
            };
            let count = if *spot { 1 } else { 6 };
            result[first..first + count].fill(Some(Arc::clone(set)));
        }
        result
    }
}

#[cfg(test)]
mod tests;
