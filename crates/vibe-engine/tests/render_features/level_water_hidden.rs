//! REQ-RND-093, criterion 2: level water changes its own pixels and what mirrors them, and
//! nothing else (issue #1711). A sheet under the floor is in the view of the camera, and the
//! renderer takes it for water, but it has no pixel. So the picture is the one with an ordinary
//! sheet there, bit for bit, whatever a game has switched on. Water over a bed is compared with a
//! pane of glass.

use crate::common::*;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, ClearCoat, ContactShadowSettings, ContactShadows, Exposure,
    IndirectLight, LampShadows, LevelWater, LitAir, LocalExposure, LocalExposureSettings, Material,
    Occlusion, QualityTier, Reflections, RenderConfig, Smoothing, SunShadows, Surface, WaterBed,
    WaterDepth, WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

/// What the sheet is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sheet {
    Plain,
    /// Seen through, as water over a bed is: it throws no shadow, and no probe sees it.
    Pane,
    Water,
    WaterOverABed,
}

fn lay(scene: &mut TestScene, sheet: Sheet, height: f32) {
    let plane = scene.doc.spawn_plane().position(0., height, 0.);
    let plane = plane.scale(2., 1., 2.).material(matte(0.3, 0.3, 0.3));
    let water = LevelWater { ripples: 0. };
    let see_through = Material {
        base_color: Vec4::new(0.3, 0.3, 0.3, 0.5),
        ..matte(1., 1., 1.)
    };
    match sheet {
        Sheet::Plain => plane,
        Sheet::Pane => plane.material(see_through),
        Sheet::Water => plane.component("LevelWater", &water),
        Sheet::WaterOverABed => {
            let depth = WaterDepth::default();
            plane
                .component("LevelWater", &water)
                .component("WaterDepth", &depth)
        }
    }
    .build();
}

/// A metal floor of two parts, the right one as rough as anything can be, under a wall that glows.
/// On it stand a matt cube, a cube with a clear coat and one of glass. The sheet lies 0.25 m
/// deeper, or as much higher than the floor when it is `seen`.
fn scene(sheet: Sheet, is_seen: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 1., 4.), Vec3::new(0., 0.2, 0.));
    scene.exposed(4.);
    let metal = |roughness: f32| Material {
        base_color: Vec4::new(0.9, 0.9, 0.9, 1.),
        metallic: 1.,
        roughness,
        ..Default::default()
    };
    for (x, roughness) in [(-5., 0.4), (5., 1.)] {
        let half = scene.doc.spawn_plane().position(x, 0., 0.);
        half.scale(10., 1., 20.).material(metal(roughness)).build();
    }
    let height = if is_seen { 0.25 } else { -0.25 };
    lay(&mut scene, sheet, height);
    let wall = Vec3::new(10., 4., 0.1);
    scene.cube(Vec3::new(5., 2., -2.), wall, glowing(Vec3::ONE, 4.));
    let coated = Material {
        clearcoat: 1.,
        clearcoat_roughness: 0.1,
        ..matte(0.6, 0.1, 0.1)
    };
    let glass = Material {
        base_color: Vec4::new(0.2, 0.5, 0.8, 0.4),
        ..matte(1., 1., 1.)
    };
    let things = [
        (Vec3::new(-1.6, 0.3, 0.6), matte(0.2, 0.6, 0.3)),
        (Vec3::new(-0.8, 0.3, 1.2), coated),
        (Vec3::new(1.4, 0.3, 1.6), glass),
    ];
    for (place, material) in things {
        scene.cube(place, Vec3::splat(0.6), material);
    }
    scene.sun(sun_light());
    scene
}

/// The reflections of a level with another limit of the roughness.
fn reflections(tier: QualityTier, roughness_threshold: f32) -> Reflections {
    let mut settings = tier.ssr_settings();
    settings.roughness_threshold = roughness_threshold;
    Reflections::ScreenSpace(settings)
}

/// What a game can switch on that reads the solid surfaces, each with its name.
fn choices() -> Vec<(&'static str, RenderConfig)> {
    let of = |change: &dyn Fn(&mut RenderConfig)| {
        let mut config = RenderConfig::default();
        change(&mut config);
        config
    };
    let everything = |config: &mut RenderConfig| {
        config.sun_shadows = SunShadows::of(QualityTier::High);
        config.lamp_shadows = LampShadows::of(QualityTier::High);
        config.contact_shadows = ContactShadows::ScreenSpace(ContactShadowSettings::default());
        config.occlusion = Occlusion::ScreenSpace(QualityTier::High.ssao_settings());
        config.indirect_light = IndirectLight::Probes;
        config.clear_coat = ClearCoat::Layer;
        config.lit_air = LitAir::Volume;
        config.reflections = reflections(QualityTier::High, 1.);
        config.smoothing = Smoothing::Temporal;
        config.exposure = Exposure::Adapting(AutoExposure::default());
        config.local_exposure = LocalExposure::BilateralGrid(LocalExposureSettings::default());
        config.bloom = Bloom::Glow(BloomSettings::default());
    };
    vec![
        ("the default", of(&|_| ())),
        (
            "reflections to 0.6",
            of(&|c| c.reflections = reflections(QualityTier::High, 0.6)),
        ),
        (
            "reflections to 1",
            of(&|c| c.reflections = reflections(QualityTier::High, 1.)),
        ),
        (
            "low reflections to 1",
            of(&|c| c.reflections = reflections(QualityTier::Low, 1.)),
        ),
        (
            "reflections past 1",
            of(&|c| c.reflections = reflections(QualityTier::Medium, 2.)),
        ),
        (
            "a coat under reflections to 1",
            of(&|c| {
                c.clear_coat = ClearCoat::Layer;
                c.reflections = reflections(QualityTier::High, 1.);
            }),
        ),
        (
            "a blended bed without a mirrored view",
            of(&|c| {
                c.water_bed = WaterBed::Blended;
                c.water_reflection = WaterReflection::SkyAndProbes;
                c.reflections = reflections(QualityTier::High, 1.);
            }),
        ),
        ("everything", of(&everything)),
    ]
}

/// Every value of the picture after eight frames, and of the one that a display shows next.
fn pictures(scene: &TestScene, config: &RenderConfig) -> Option<(Vec<u32>, Vec<u8>)> {
    let mut renderer = scene.renderer(config)?;
    let light = renderer.render_hdr(8).expect("a picture").into_raw();
    let shown = renderer.render(1).expect("a picture").into_raw();
    Some((light.into_iter().map(f32::to_bits).collect(), shown))
}

/// How many values of two pictures differ.
fn differences<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

fn no_dry_pixel_changes(surface: Surface) {
    for (name, mut config) in choices() {
        config.surface = surface;
        let kinds = [
            (Sheet::Plain, Sheet::Water),
            (Sheet::Pane, Sheet::WaterOverABed),
        ];
        for (without, sheet) in kinds {
            let plain = require_gpu!(pictures(&scene(without, false), &config));
            let water = pictures(&scene(sheet, false), &config).expect("same GPU");
            let light = differences(&plain.0, &water.0);
            let shown = differences(&plain.1, &water.1);
            println!("{surface:?}, {sheet:?}, {name}: {light} and {shown} values differ");
            assert_eq!((light, shown), (0, 0), "{surface:?}, {sheet:?}, {name}");
        }
    }
}

#[test]
fn req_rnd_093_water_that_nobody_sees_changes_no_pixel_with_deferred_light() {
    no_dry_pixel_changes(Surface::Deferred);
}

#[test]
fn req_rnd_093_water_that_nobody_sees_changes_no_pixel_with_forward_light() {
    no_dry_pixel_changes(Surface::Forward);
}

// The control: above the floor the same sheet is water in the picture.
#[test]
fn req_rnd_093_the_same_sheet_above_the_floor_is_water() {
    let config = RenderConfig::default();
    let plain = require_gpu!(pictures(&scene(Sheet::Plain, true), &config));
    let water = pictures(&scene(Sheet::Water, true), &config).expect("same GPU");
    let changed = differences(&plain.1, &water.1);
    println!("{changed} values of the display differ");
    assert!(changed > 3_000, "no water: {changed} values differ");
}

// The other way round: what a reflection finds beside the water does not reach its pixels.
#[test]
fn req_rnd_093_reflections_on_the_screen_leave_the_water_as_it_is() {
    let both = [Surface::Deferred, Surface::Forward];
    let kinds = both.map(|surface| [(surface, Sheet::Water), (surface, Sheet::WaterOverABed)]);
    for (surface, sheet) in kinds.into_iter().flatten() {
        let scene = scene(sheet, true);
        let light = |reflections: Reflections| {
            let config = RenderConfig {
                surface,
                reflections,
                ..Default::default()
            };
            let picture = scene.renderer(&config)?.render_hdr(4).expect("a picture");
            let places = [(-0.3, 0.6), (0., 0.), (0.4, 0.4), (0.8, 0.8)];
            Some(places.map(|(x, z)| {
                let (x, y) = scene.pixel(Vec3::new(x, 0.25, z), WIDTH, HEIGHT);
                Vec3::from_slice(&picture.get_pixel(x, y).0[..3])
            }))
        };
        let without = require_gpu!(light(Reflections::SkyOnly));
        assert!(without.iter().all(|light| light.is_finite()));
        for limit in [0.6, 1., 2.] {
            let with = light(reflections(QualityTier::High, limit)).expect("same GPU");
            println!("{surface:?}, {sheet:?} to {limit}: {with:?} for {without:?}");
            assert_eq!(with, without, "{surface:?}, {sheet:?} to {limit}");
        }
    }
}

// Without another solid thing in the view the pass of the solid surfaces ends early.
#[test]
fn req_rnd_093_the_sky_over_water_alone_is_the_sky_over_ground() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let sky = |is_water: bool| {
            let mut scene = TestScene::new(Vec3::new(0., 2., 6.), Vec3::new(0., 1.5, 0.));
            let sheet = scene.doc.spawn_plane().scale(4., 1., 4.);
            let sheet = sheet.material(matte(0.3, 0.3, 0.3));
            if is_water {
                sheet.component("LevelWater", &LevelWater { ripples: 0. })
            } else {
                sheet
            }
            .build();
            scene.sun(sun_light());
            let config = RenderConfig {
                surface,
                ..Default::default()
            };
            let picture = scene.renderer(&config)?.render_hdr(3).expect("a picture");
            let row = 4 * WIDTH as usize;
            // The upper third of the picture has nothing but sky.
            let values = picture
                .into_raw()
                .into_iter()
                .take(row * HEIGHT as usize / 3);
            Some(values.map(f32::to_bits).collect::<Vec<_>>())
        };
        let ground = require_gpu!(sky(false));
        let water = sky(true).expect("same GPU");
        assert_eq!(differences(&ground, &water), 0, "{surface:?}");
    }
}
