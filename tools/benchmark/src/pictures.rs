//! Draws a fixed set of pictures, to show that a change left them as they were
//! (REQ-RND-031).
//!
//! Every picture depends only on the code: the scenes are generated, the camera follows the
//! number of the frame, and each frame takes the same time.

mod air;

use std::path::Path;

use image::RgbaImage;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::DebugVisualization;
use vibe_engine::renderer::{
    AerialPerspective, Bloom, ContactShadows, Exposure, FxaaSettings, IndirectLight, LampShadows,
    Material, Occlusion, PointLight, Reflections, RenderConfig, Smoothing, SpotLight, SunShadows,
    Surface, Tonemapping, Transparent,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::game_2d;
use crate::scenes::{self, Scene};

/// Size of every picture. Small, so that the whole set takes about a minute.
const SIZE: (u32, u32) = (640, 360);
/// Frames before the picture is taken. The camera moves in each, so that what depends on
/// motion and on earlier frames is part of the picture.
const FRAMES: u32 = 40;

/// One picture of the set: a name, and the settings it is drawn with.
struct Shot {
    name: String,
    config: RenderConfig,
}

fn shot(name: &str, change: impl FnOnce(&mut RenderConfig)) -> Shot {
    let mut config = crate::config(Surface::Deferred);
    change(&mut config);
    Shot {
        name: name.to_string(),
        config,
    }
}

/// Every feature off once, both ways to light solid objects, every curve of tone mapping and
/// every debug view.
fn shots() -> Vec<Shot> {
    let mut shots = feature_shots();
    let curves = [
        ("none", Tonemapping::None),
        ("reinhard", Tonemapping::Reinhard),
        ("filmic", Tonemapping::Filmic),
        ("agx", Tonemapping::AgX),
    ];
    for (name, curve) in curves {
        shots.push(shot(&format!("tone-{name}"), |c| {
            c.tonemapping = curve;
        }));
    }
    let views = [
        ("depth", DebugVisualization::Depth),
        ("hiz", DebugVisualization::HiZ),
        ("cascades", DebugVisualization::ShadowCascades),
        ("shadow-atlas", DebugVisualization::ShadowAtlas),
        ("overdraw", DebugVisualization::Overdraw),
    ];
    for (name, view) in views {
        shots.push(shot(&format!("debug-{name}"), |c| {
            c.debug.mode = Some(view);
        }));
    }
    shots
}

/// All features, both ways to light solid objects, the default configuration, every feature
/// off once, and half the resolution.
fn feature_shots() -> Vec<Shot> {
    vec![
        shot("all", |_| {}),
        shot("all-forward", |c| {
            c.surface = Surface::Forward;
        }),
        Shot {
            name: "default".to_string(),
            config: RenderConfig::default(),
        },
        shot("no-shadows", |c| {
            c.sun_shadows = SunShadows::None;
            c.lamp_shadows = LampShadows::None;
            c.contact_shadows = ContactShadows::None;
        }),
        shot("no-contact-shadows", |c| {
            c.contact_shadows = ContactShadows::None;
        }),
        shot("no-ssao", |c| c.occlusion = Occlusion::None),
        shot("no-indirect-light", |c| {
            c.indirect_light = IndirectLight::SkyOnly;
        }),
        shot("no-ssr", |c| c.reflections = Reflections::SkyOnly),
        shot("no-bloom", |c| c.bloom = Bloom::None),
        shot("no-transparent", |c| c.transparent = Transparent::None),
        shot("no-aerial-perspective", |c| {
            c.aerial_perspective = AerialPerspective::None;
        }),
        shot("no-auto-exposure", |c| c.exposure = Exposure::Fixed),
        shot("no-taa", |c| c.smoothing = Smoothing::None),
        shot("fxaa", |c| {
            c.smoothing = Smoothing::Fast(FxaaSettings::default());
        }),
        shot("scale-half", |c| c.output.scale = 0.5),
    ]
}

/// A small scene in which every feature has something to show: metal and rough surfaces, a
/// glowing and a transparent one, a wall that holds back the light of the sky, and lamps that
/// cast shadows.
fn features_scene() -> Scene {
    let path = vec![
        (Vec3::new(0.0, 2.2, 7.0), Vec3::new(0.0, 0.8, 0.0)),
        (Vec3::new(1.5, 2.0, 6.5), Vec3::new(0.2, 0.8, 0.0)),
    ];
    let mut scene = scenes::new("features", 60.0, path);
    let doc = &mut scene.document;
    let floor = doc.spawn_plane().scale(20.0, 1.0, 20.0);
    let _ = floor.material(grey(0.5, 0.25, 0.0)).build();
    let wall = doc.spawn_cube().scale(8.0, 4.0, 0.3);
    let _ = wall
        .position(0.0, 2.0, -2.5)
        .material(Material::from_rgb(0.7, 0.2, 0.15))
        .build();
    let roof = doc.spawn_cube().scale(8.0, 0.3, 3.0);
    let _ = roof
        .position(0.0, 4.0, -1.0)
        .material(grey(0.8, 0.9, 0.0))
        .build();
    objects(doc);
    lamps(doc);
    scene
}

fn grey(tone: f32, roughness: f32, metallic: f32) -> Material {
    Material {
        base_color: Vec4::new(tone, tone, tone, 1.0),
        roughness,
        metallic,
        ..Default::default()
    }
}

/// A metal sphere, a blue one, a cube, a small sphere that glows and a pane of green glass.
fn objects(doc: &mut SceneDocument) {
    let _ = doc
        .spawn_sphere()
        .position(-2.0, 0.5, 0.0)
        .material(grey(0.9, 0.15, 1.0))
        .build();
    let _ = doc
        .spawn_sphere()
        .position(0.0, 0.5, 0.5)
        .material(Material::from_rgb(0.2, 0.5, 0.8))
        .build();
    let _ = doc
        .spawn_cube()
        .position(2.0, 0.5, 0.0)
        .material(grey(0.6, 0.6, 0.0))
        .build();
    let glow = Material {
        emissive: Vec3::new(1.0, 0.6, 0.2),
        emissive_intensity: 8.0,
        ..grey(0.1, 0.5, 0.0)
    };
    let _ = doc
        .spawn_sphere()
        .scale(0.4, 0.4, 0.4)
        .position(1.0, 0.3, 1.5)
        .material(glow)
        .build();
    let glass = Material {
        base_color: Vec4::new(0.3, 0.9, 0.4, 0.4),
        ..grey(1.0, 0.1, 0.0)
    };
    let _ = doc
        .spawn_cube()
        .scale(1.5, 1.5, 0.1)
        .position(-0.8, 0.75, 2.0)
        .material(glass)
        .build();
}

/// A point light and a spot light, both with shadows.
fn lamps(doc: &mut SceneDocument) {
    let lamp = PointLight::new(Vec3::new(1.0, 0.8, 0.6), 8.0)
        .with_intensity(15.0)
        .with_shadows(true);
    let _ = doc
        .spawn("Lamp")
        .position(-3.0, 2.0, 1.0)
        .component("PointLight", &lamp)
        .build();
    let spot = SpotLight::new(Vec3::NEG_Y, Vec3::new(0.6, 0.7, 1.0), 10.0, 0.5)
        .with_intensity(30.0)
        .with_shadows(true);
    let _ = doc
        .spawn("Spot")
        .position(2.5, 3.5, 1.0)
        .component("SpotLight", &spot)
        .build();
}

/// Draws `frames` frames along the path of `scene` and returns the last one.
fn draw(
    scene: &Scene,
    config: &RenderConfig,
    size: (u32, u32),
    frames: u32,
) -> Result<RgbaImage, String> {
    let mut renderer =
        HeadlessRenderer::new(scene.document.clone(), config.clone(), size.0, size.1)?;
    for frame in 0..frames - 1 {
        let part = frame as f32 / (frames - 1) as f32;
        let (position, rotation) = scenes::camera_at(&scene.path, part);
        renderer.move_camera(position, rotation);
        renderer.run(1)?;
    }
    let (position, rotation) = scenes::camera_at(&scene.path, 1.0);
    renderer.move_camera(position, rotation);
    renderer.render(1)
}

/// Draws the whole set into a folder, one PNG file for each picture.
pub fn write(folder: &str, sponza: Option<String>) -> Result<(), String> {
    let folder = Path::new(folder);
    std::fs::create_dir_all(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    let save = |name: &str, picture: RgbaImage| {
        let path = folder.join(format!("{name}.png"));
        println!("{}", path.display());
        picture
            .save(&path)
            .map_err(|err| format!("{}: {err}", path.display()))
    };
    let features = features_scene();
    for shot in shots() {
        save(&shot.name, draw(&features, &shot.config, SIZE, FRAMES)?)?;
    }
    for (name, scene, config) in air::shots(features_scene) {
        save(name, draw(&scene, &config, SIZE, FRAMES)?)?;
    }
    // The scenes of the benchmark, on a short piece in the middle of their paths.
    for mut scene in scenes::all(sponza)? {
        let middle = scenes::camera_at_points(&scene.path, 0.3, 0.33);
        scene.path = middle;
        let config = crate::config(Surface::Deferred);
        let picture = draw(&scene, &config, SIZE, FRAMES)?;
        save(&format!("scene-{}", scene.name), picture)?;
    }
    save("game-2d", game_2d::draw(SIZE)?)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// The last picture of a run of `frames` frames, with every feature on. `None` without
    /// a GPU, unless `VIBE_REQUIRE_GPU` is set.
    fn short_run(frames: u32) -> Option<RgbaImage> {
        let config = crate::config(Surface::Deferred);
        match draw(&features_scene(), &config, (160, 90), frames) {
            Ok(picture) => Some(picture),
            Err(err)
                if err.contains("adapter") && std::env::var_os("VIBE_REQUIRE_GPU").is_none() =>
            {
                eprintln!("Skipped, no GPU: {err}");
                None
            }
            Err(err) => panic!("{err}"),
        }
    }

    /// The version of each slot that a configuration chooses, as `slot: version`. The
    /// matches name every version, so that a new one does not compile until it is here.
    fn versions(c: &RenderConfig) -> Vec<String> {
        let chosen = [shadow_versions(c), light_versions(c), picture_versions(c)];
        chosen
            .iter()
            .flatten()
            .map(|(slot, version)| format!("{slot}: {version}"))
            .collect()
    }

    /// The slots of solid objects, shadows and indirect light.
    fn shadow_versions(c: &RenderConfig) -> Vec<(&'static str, &'static str)> {
        let surface = match c.surface {
            Surface::Deferred => "deferred",
            Surface::Forward => "forward",
            Surface::None => "none",
        };
        let sun = match c.sun_shadows {
            SunShadows::Cascades(_) => "cascades",
            SunShadows::None => "none",
        };
        let lamps = match c.lamp_shadows {
            LampShadows::SharedMaps { .. } => "shared-maps",
            LampShadows::None => "none",
        };
        let contact = match c.contact_shadows {
            ContactShadows::ScreenSpace(_) => "screen-space",
            ContactShadows::None => "none",
        };
        let indirect = match c.indirect_light {
            IndirectLight::Probes => "probes",
            IndirectLight::SkyOnly => "sky-only",
        };
        vec![
            ("surface", surface),
            ("sun_shadows", sun),
            ("lamp_shadows", lamps),
            ("contact_shadows", contact),
            ("indirect_light", indirect),
        ]
    }

    /// The slots of occlusion, reflections, transparent objects, the air and smoothing.
    fn light_versions(c: &RenderConfig) -> Vec<(&'static str, &'static str)> {
        // A feature of the game is not a version of the engine.
        let occlusion = match c.occlusion {
            Occlusion::ScreenSpace(_) => "screen-space",
            Occlusion::Custom(_) => "of-the-game",
            Occlusion::None => "none",
        };
        let reflections = match c.reflections {
            Reflections::ScreenSpace(_) => "screen-space",
            Reflections::SkyOnly => "sky-only",
        };
        let transparent = match c.transparent {
            Transparent::SortedBlended => "sorted-blended",
            Transparent::None => "none",
        };
        let air = match c.aerial_perspective {
            AerialPerspective::Volume(_) => "volume",
            AerialPerspective::None => "none",
        };
        let smoothing = match c.smoothing {
            Smoothing::Temporal => "temporal",
            Smoothing::Fast(_) => "fast",
            Smoothing::None => "none",
            Smoothing::FixedView(_) => "fixed-view",
        };
        vec![
            ("occlusion", occlusion),
            ("reflections", reflections),
            ("transparent", transparent),
            ("aerial_perspective", air),
            ("smoothing", smoothing),
        ]
    }

    /// The slots of exposure, bloom and tone mapping.
    fn picture_versions(c: &RenderConfig) -> Vec<(&'static str, &'static str)> {
        let exposure = match c.exposure {
            Exposure::Adapting(_) => "adapting",
            Exposure::Fixed => "fixed",
        };
        let bloom = match c.bloom {
            Bloom::Glow(_) => "glow",
            Bloom::None => "none",
        };
        let tonemapping = match c.tonemapping {
            Tonemapping::None => "none",
            Tonemapping::Reinhard => "reinhard",
            Tonemapping::ACES => "aces",
            Tonemapping::Filmic => "filmic",
            Tonemapping::AgX => "agx",
        };
        vec![
            ("exposure", exposure),
            ("bloom", bloom),
            ("tonemapping", tonemapping),
        ]
    }

    /// REQ-RND-031, criterion 1: the set draws every version of every slot of the engine at
    /// least once.
    #[test]
    fn req_rnd_031_the_set_has_every_version_of_every_slot() {
        let mut drawn: BTreeSet<String> =
            shots().iter().flat_map(|s| versions(&s.config)).collect();
        drawn.extend(versions(&sprite_game::render_config()));
        let every = [
            "surface: deferred",
            "surface: forward",
            "surface: none",
            "sun_shadows: cascades",
            "sun_shadows: none",
            "lamp_shadows: shared-maps",
            "lamp_shadows: none",
            "contact_shadows: screen-space",
            "contact_shadows: none",
            "indirect_light: probes",
            "indirect_light: sky-only",
            "occlusion: screen-space",
            "occlusion: none",
            "reflections: screen-space",
            "reflections: sky-only",
            "transparent: sorted-blended",
            "transparent: none",
            "aerial_perspective: volume",
            "aerial_perspective: none",
            "smoothing: temporal",
            "smoothing: fast",
            "smoothing: none",
            "smoothing: fixed-view",
            "exposure: adapting",
            "exposure: fixed",
            "bloom: glow",
            "bloom: none",
            "tonemapping: none",
            "tonemapping: reinhard",
            "tonemapping: aces",
            "tonemapping: filmic",
            "tonemapping: agx",
        ];
        let missing: Vec<&str> = every
            .into_iter()
            .filter(|version| !drawn.contains(*version))
            .collect();
        assert!(missing.is_empty(), "no picture draws {missing:?}");
    }

    /// Criterion 3: a picture depends only on the number of the frame.
    #[test]
    fn req_rnd_015_two_runs_draw_the_same_picture() {
        let Some(first) = short_run(8) else {
            return;
        };
        let second = short_run(8).expect("the first run had a GPU");
        assert!(first == second, "the two runs differ");

        // The comparison can fail: a run with one frame more ends with another picture.
        let longer = short_run(9).expect("the first run had a GPU");
        assert!(first != longer, "the number of the frame changes nothing");
    }
}
