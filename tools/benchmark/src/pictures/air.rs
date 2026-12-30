//! Pictures of each kind of fog that the engine had before the fog got a curve, and of looks
//! of bands: a change of the fog or of the looks has to leave them as they were
//! (REQ-RND-159, criterion 10).

use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{BandEdge, LitAir, RenderConfig, Surface, SurfaceLook, SurfaceLooks};
use vibe_engine::scene::SceneBuilderExt;

use crate::scenes::Scene;

fn fog(mode: FogMode) -> FogSettings {
    FogSettings {
        enabled: true,
        mode,
        color: [0.55, 0.62, 0.7],
        density: 0.06,
        start: 3.0,
        end: 30.0,
        ..FogSettings::default()
    }
}

/// The scene in a fog.
fn in_fog(mut scene: Scene, fog: &FogSettings) -> Scene {
    let air = scene.document.spawn("Air");
    let _ = air.component("FogSettings", fog).build();
    scene
}

/// The scene with a look of three bands on every material.
fn with_bands(mut scene: Scene) -> Scene {
    let edge = |at| BandEdge { at, soft: 0.05 };
    let bands = SurfaceLook {
        edges: vec![edge(0.2), edge(0.7)],
        levels: vec![0.0, 0.5, 1.0],
        ..SurfaceLook::named("bands")
    };
    let looks = SurfaceLooks {
        looks: vec![bands],
        default_look: Some("bands".to_owned()),
    };
    let entity = scene.document.spawn("Looks");
    let _ = entity.component("SurfaceLooks", &looks).build();
    scene
}

/// The name, the scene and the settings of each picture, of a scene that `scene` makes.
pub(super) fn shots(scene: fn() -> Scene) -> Vec<(&'static str, Scene, RenderConfig)> {
    let deferred = || crate::config(Surface::Deferred);
    let forward = || crate::config(Surface::Forward);
    let lit_air = RenderConfig {
        lit_air: LitAir::Volume,
        ..deferred()
    };
    let high = FogSettings {
        height_falloff: 0.4,
        base_height: 0.5,
        ..fog(FogMode::Exponential)
    };
    let lit = FogSettings {
        lit: true,
        ..fog(FogMode::Exponential)
    };
    let exponential = fog(FogMode::Exponential);
    let (linear, squared) = (fog(FogMode::Linear), fog(FogMode::ExponentialSquared));
    vec![
        ("fog-exponential", in_fog(scene(), &exponential), deferred()),
        (
            "fog-exponential-forward",
            in_fog(scene(), &exponential),
            forward(),
        ),
        ("fog-linear", in_fog(scene(), &linear), deferred()),
        ("fog-squared", in_fog(scene(), &squared), deferred()),
        ("fog-by-height", in_fog(scene(), &high), deferred()),
        ("fog-lit-air", in_fog(scene(), &lit), lit_air),
        ("looks", with_bands(scene()), deferred()),
        ("looks-forward", with_bands(scene()), forward()),
        (
            "looks-in-fog",
            in_fog(with_bands(scene()), &exponential),
            deferred(),
        ),
    ]
}
