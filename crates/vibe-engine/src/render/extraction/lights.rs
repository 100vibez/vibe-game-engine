//! The lights of the world, as the renderer uses them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glam::Vec3;
use vibe_core::ecs::{Active, Component, Entity, With, World};
use vibe_core::Transform;
use vibe_renderer::{
    AmbientGround, AmbientLight, DirectionalLight, DirectionalLightUniform, LampUniform, Lighting,
    PointLight, SpotLight,
};

use super::{world_rotation, world_transform};

/// Light data collected from the world, with positions and directions in world
/// space.
pub(crate) struct CollectedLights {
    pub ambient: Option<AmbientLight>,
    /// The colour of the ground of the scene, if it states one (REQ-RND-168).
    pub ground: Option<AmbientGround>,
    /// How the lights light the surfaces that name a look, if the scene has looks.
    pub looks: Option<vibe_renderer::SurfaceLooks>,
    pub directional: Vec<DirectionalLight>,
    pub point: Vec<(Vec3, PointLight)>,
    pub spot: Vec<(Vec3, SpotLight)>,
    pub exclusions: HashMap<Entity, Arc<HashSet<Entity>>>,
    pub shadow_world: u64,
    pub lamp_entities: Vec<(Entity, bool)>,
}

/// Moving a lamp between active and inactive tables can reorder the other rows.
/// Keep the packed records, cluster indices and shadow tie breaks in entity order.
/// The table filter excludes inactive lamps before any per-lamp work.
fn local_lamps<L: Component + Clone>(
    world: &mut World,
    orient: impl Fn(&World, Entity, &mut L),
) -> (Vec<(Vec3, L)>, Vec<Entity>) {
    let mut query = world.query_filtered::<(Entity, &L), (With<Transform>, Active)>();
    let mut active: Vec<_> = query.iter(world).collect();
    active.sort_unstable_by_key(|(entity, _)| *entity);
    active
        .into_iter()
        .map(|(entity, light)| {
            let position = world_transform(world, entity).w_axis.truncate();
            let mut light = light.clone();
            orient(world, entity, &mut light);
            ((position, light), entity)
        })
        .unzip()
}

/// Collects the active lights, in the order that the renderer uses.
pub(crate) fn collect_lights(world: &mut World) -> CollectedLights {
    let ambient = world.get_resource::<AmbientLight>().cloned();
    let ground = world.get_resource::<AmbientGround>().cloned();
    let mut query = world.query_filtered::<(Entity, &DirectionalLight), Active>();
    let mut suns: Vec<_> = query.iter(world).collect();
    suns.sort_unstable_by_key(|(entity, _)| *entity);
    let directional = suns
        .into_iter()
        .map(|(entity, light)| {
            let mut light = light.clone();
            light.direction = world_rotation(world, entity) * light.direction;
            light
        })
        .collect();
    let (point, points) = local_lamps(world, |_, _, _: &mut PointLight| {});
    let (spot, spots) = local_lamps(world, |world, entity, light: &mut SpotLight| {
        light.direction = world_rotation(world, entity) * light.direction;
    });
    CollectedLights {
        ambient,
        ground,
        looks: super::looks::looks(world),
        directional,
        point,
        spot,
        shadow_world: crate::render::lamp_shadow::world_key(world),
        exclusions: crate::render::lamp_shadow::collect(world),
        lamp_entities: points
            .into_iter()
            .map(|entity| (entity, false))
            .chain(spots.into_iter().map(|entity| (entity, true)))
            .collect(),
    }
}

/// Finds the first directional light that casts shadows.
pub(crate) fn find_shadow_casting_light(lights: &CollectedLights) -> Option<&DirectionalLight> {
    lights.directional.iter().find(|light| light.cast_shadows)
}

/// Describes the collected lights for the GPU.
pub(crate) fn build_lighting(lights: &CollectedLights) -> Lighting {
    let mut uniform = Lighting::new();

    // Set ambient light
    if let Some(ref ambient) = lights.ambient {
        uniform.set_ambient(ambient.color, ambient.intensity);
    } else {
        // Default ambient if none specified
        uniform.set_ambient(Vec3::new(0.1, 0.1, 0.1), 1.0);
    }
    uniform.set_ground(lights.ground.as_ref().map(|ground| ground.color));

    // Add directional lights. The shader applies the shadow map to the first
    // one, so the light that casts it has to come first.
    let caster = find_shadow_casting_light(lights);
    let others = lights
        .directional
        .iter()
        .filter(|light| !caster.is_some_and(|caster| std::ptr::eq(caster, *light)));
    for light in caster.into_iter().chain(others) {
        let light_uniform = DirectionalLightUniform::from_component(light);
        uniform.add_directional_light(light_uniform);
    }

    // Point lights first, as `assign_local_shadows` expects.
    for (position, light) in &lights.point {
        uniform.add_lamp(LampUniform::from_point(light, *position));
    }
    for (position, light) in &lights.spot {
        uniform.add_lamp(LampUniform::from_spot(light, *position));
    }

    // If no lights in scene, add a default directional light
    if lights.directional.is_empty() && lights.point.is_empty() && lights.spot.is_empty() {
        // A sun that gives a white surface facing it the luminance 1, which the picture
        // shows as it is without a `CameraExposure` (ADR-0040). The sky follows it.
        let default_light = DirectionalLightUniform::from_components(
            Vec3::new(-0.3, -1.0, -0.5).normalize(),
            Vec3::ONE,
            std::f32::consts::PI,
        );
        uniform.add_directional_light(default_light);
        log::debug!("No lights in scene, using default directional light");
    }

    uniform
}

impl CollectedLights {
    pub(in crate::render) fn prepare_shadow_layers(
        &self,
        resources: &mut vibe_renderer::pass::PassResources,
        lamps: &mut [LampUniform],
        camera: &super::CameraData,
        resolution: u32,
    ) {
        // Orthographic lamps are ranked by distance from the line of sight.
        let parallel = (camera.projection.w_axis.w != 0.0).then(|| camera.view.row(2).truncate());
        resources.local_shadow_matrices =
            vibe_renderer::local_shadows::assign_local_shadows_at_resolution(
                lamps,
                &self.point,
                &self.spot,
                camera.position,
                parallel,
                resolution,
            );
        resources.shadow_world = self.shadow_world;
        resources.shadow_submission = Some(Arc::default());
        resources.shadow_owners =
            self.owners_by_layer(lamps, resources.local_shadow_matrices.len());
        resources.local_shadow_exclusions =
            self.excluded_by_layer(lamps, resources.local_shadow_matrices.len());
    }
}
