//! The light, the exposure and the effects. The table in the description of the crate has
//! the values with their units.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, CameraExposure, ContactShadowSettings, ContactShadows,
    DirectionalLight, Exposure, IndirectLight, LampShadows, Occlusion, QualityTier, Reflections,
    RenderConfig, Skybox, Smoothing, SunShadows, Tonemapping,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// Where the light of the sun goes. Its length does not matter.
pub const SUN_DIRECTION: Vec3 = Vec3::new(-0.25, -1.0, -0.2);
/// Light of the sun that arrives on a surface facing it, in lux: a clear day.
pub const SUN_ILLUMINANCE: f32 = 100_000.0;
/// The colour of daylight at about 5,500 K.
pub const SUN_COLOR: Vec3 = Vec3::new(1.0, 0.95, 0.88);
/// The EV100 of the camera, for the courtyard, which is mostly in the shade. The automatic
/// exposure works around it, and without the automatic exposure it is the one that is shown.
pub const EV100: f32 = 10.0;
/// Exposure in stops, added to the one that follows the picture.
pub const EXPOSURE_STOPS: f32 = 0.0;

/// The sun, with shadows.
#[must_use]
pub fn sun() -> DirectionalLight {
    DirectionalLight::new(SUN_DIRECTION, SUN_COLOR)
        .with_intensity(SUN_ILLUMINANCE)
        .with_shadows(true)
}

/// The sky of a clear day, which follows the sun. There is no light besides these two: what
/// reaches the arcades is their light, reflected by the walls and the floor.
#[must_use]
pub fn sky() -> Skybox {
    Skybox::procedural()
}

/// The exposure that the camera of a scene with this light needs.
#[must_use]
pub fn camera_exposure() -> CameraExposure {
    CameraExposure::new(EV100)
}

/// The exposure follows the brightness of the picture. The limits are in stops, and the
/// speeds say how fast it follows: at 1, two thirds of the way take a second.
#[must_use]
pub fn exposure() -> Exposure {
    Exposure::Adapting(AutoExposure {
        lowest: -8.0,
        highest: 4.0,
        speed_to_bright: 3.0,
        speed_to_dark: 1.0,
    })
}

/// Every effect is on, as in a game with the default quality: shadows of the high tier,
/// ambient occlusion and reflections of the medium tier, and the defaults of the rest.
#[must_use]
pub fn config() -> RenderConfig {
    let mut config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        indirect_light: IndirectLight::Probes,
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        bloom: Bloom::Glow(BloomSettings::default()),
        exposure: exposure(),
        smoothing: Smoothing::Temporal,
        tonemapping: Tonemapping::ACES,
        ..Default::default()
    };
    config.output.exposure = EXPOSURE_STOPS;
    config
}

/// Adds the sun, the sky and the model to a scene. The scene needs a camera of its own, with
/// [`camera_exposure`].
pub fn spawn(document: &mut SceneDocument, model: &str) {
    let _ = document
        .spawn("Sun")
        .component("DirectionalLight", &sun())
        .build();
    let _ = document.spawn("Sky").component("Skybox", &sky()).build();
    let _ = document.spawn("Sponza").mesh_asset(model).build();
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_engine::ecs::World;
    use vibe_engine::prelude::{Mesh, SceneSpawner};

    /// Criterion 4: what a scene gets is what the constants say. The registry of the engine
    /// knows the names of the components.
    #[test]
    fn req_rnd_016_the_scene_has_the_light_of_the_settings() {
        let mut document = SceneDocument::new("Test");
        spawn(&mut document, "sponza.gltf");
        let mut world = World::new();
        world.insert_resource(vibe_engine::component_registry());
        let (_, warnings) =
            SceneSpawner::spawn_reporting(&mut world, &document).expect("the scene can be spawned");
        assert!(warnings.is_empty(), "{warnings:?}");

        let suns: Vec<_> = world.query::<&DirectionalLight>().iter(&world).collect();
        assert_eq!(suns.len(), 1);
        assert!(suns[0].direction.distance(SUN_DIRECTION.normalize()) < 1e-6);
        assert_eq!(suns[0].intensity, SUN_ILLUMINANCE);
        assert_eq!(suns[0].color, SUN_COLOR);
        assert!(suns[0].cast_shadows);
        let skies: Vec<_> = world.query::<&Skybox>().iter(&world).collect();
        assert_eq!(skies, [&sky()]);
        assert_eq!(world.query::<&Mesh>().iter(&world).count(), 1);
        // No light comes from nowhere.
        let mut entities = document.entities.iter();
        assert!(entities.all(|entity| !entity.components.contains_key("AmbientLight")));
    }

    /// The numbers measured so far used the defaults of the engine. When one of them
    /// changes, this fails, and the scene keeps its light until someone decides.
    #[test]
    fn the_exposure_is_the_default_of_the_engine() {
        assert_eq!(exposure(), Exposure::Adapting(AutoExposure::default()));
        assert_eq!(config().tonemapping, RenderConfig::default().tonemapping);
        assert_eq!(config().output, RenderConfig::default().output);
    }
}
