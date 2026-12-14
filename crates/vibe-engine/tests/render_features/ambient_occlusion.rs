//! Quality of screen-space ambient occlusion, which is computed at a lower
//! resolution than the picture.

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, DebugSettings, Occlusion, QualityTier, RenderConfig, SsaoSettings,
    DEFAULT_SSAO_RADIUS,
};

use crate::common::*;

fn config(ssao: bool) -> RenderConfig {
    with_settings(ssao, QualityTier::Medium.ssao_settings())
}

/// Ambient occlusion with `settings` if `ssao` is on, and none otherwise. The sky has the
/// same light in every direction: the sky without a picture follows the sun and gives a sixth
/// of its light (REQ-RND-045), which would leave occlusion, which darkens only the light of
/// the sky, little to show.
fn with_settings(ssao: bool, settings: SsaoSettings) -> RenderConfig {
    RenderConfig {
        debug: DebugSettings {
            uniform_sky: Some(1.0),
            ..Default::default()
        },
        occlusion: if ssao {
            Occlusion::ScreenSpace(settings)
        } else {
            Occlusion::None
        },
        ..Default::default()
    }
}

/// Light that a point loses when ambient occlusion is on.
fn loss(without: &Shot, with: &Shot, point: Vec3) -> f32 {
    without.luma(point) - with.luma(point)
}

/// A floor and a wall that meet at `z = -1`.
fn corner() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 1.5, 2.0), Vec3::new(0.0, 0.0, -0.5));
    let wall = matte(0.5, 0.5, 0.5);
    scene.cube(Vec3::new(0.0, 2.0, -1.5), Vec3::new(12.0, 4.0, 1.0), wall);
    scene
}

// REQ-RND-017, criterion 3
#[test]
fn occlusion_does_not_spread_over_edges() {
    // A box in front of a wall that is too far away to touch it.
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
    let grey = matte(0.5, 0.5, 0.5);
    scene.cube(
        Vec3::new(0.0, 0.0, -6.0),
        Vec3::new(40.0, 40.0, 0.2),
        grey.clone(),
    );
    scene.cube(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0), grey);
    let without = require_gpu!(scene.shoot("ao_edge_off", &config(false), 1));
    let with = scene.shoot("ao_edge_on", &config(true), 1);
    let with = with.expect("there is a GPU");

    let row = HEIGHT / 2;
    let changed = (0..WIDTH)
        .map(|x| {
            let value = |shot: &Shot| i32::from(shot.image.get_pixel(x, row).0[1]);
            (value(&without) - value(&with)).abs()
        })
        .max();
    assert!(
        changed <= Some(6),
        "nothing is occluded, but a pixel changed by {changed:?} of 255"
    );
}

// REQ-RND-017, criterion 3
#[test]
fn a_surface_keeps_its_occlusion_next_to_an_object_in_front_of_it() {
    let mut scene = corner();
    // A pole that covers a part of the corner and touches nothing near it.
    let pole = matte(0.5, 0.5, 0.5);
    scene.cube(Vec3::new(0.0, 1.0, 0.8), Vec3::new(0.06, 3.0, 0.06), pole);
    let without = require_gpu!(scene.shoot("ao_pole_off", &config(false), 1));
    let with = scene.shoot("ao_pole_on", &config(true), 1);
    let with = with.expect("there is a GPU");

    let in_corner = |x: f32| loss(&without, &with, Vec3::new(x, 0.0, -0.95));
    let far = in_corner(1.0);
    for x in [-0.16, -0.14, 0.14, 0.16] {
        let near = in_corner(x);
        assert!(
            (near - far).abs() < 0.25 * far,
            "the corner loses {near} next to the pole at {x}, and {far} elsewhere"
        );
    }
}

// REQ-RND-017, criterion 4
#[test]
fn occlusion_has_no_visible_pattern() {
    let scene = corner();
    let mut config = config(true);
    for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
        config.occlusion = Occlusion::ScreenSpace(tier.ssao_settings());
        let shot = require_gpu!(scene.shoot(&format!("ao_pattern_{tier:?}"), &config, 1));
        // Every row of the picture is at one distance from the corner.
        for z in [-0.95, -0.9, -0.8, -0.6] {
            let (_, y) = shot.pixel(Vec3::new(0.0, 0.0, z));
            let row: Vec<_> = (WIDTH / 2 - 60..WIDTH / 2 + 60)
                .map(|x| shot.image.get_pixel(x, y).0[1])
                .collect();
            let step = row.windows(2).map(|p| p[0].abs_diff(p[1])).max();
            assert!(
                step <= Some(5),
                "{tier:?}: neighbours differ by {step:?} of 255 at z = {z}"
            );
        }
    }
}

// REQ-RND-017, criterion 5
#[test]
fn occlusion_works_at_any_size() {
    let scene = corner();
    for (width, height, scale) in [(481, 271, 1.0), (480, 271, 0.77), (333, 222, 0.5)] {
        let draw = |ssao| {
            let mut config = config(ssao);
            config.output.scale = scale;
            let mut renderer = HeadlessRenderer::new(scene.doc.clone(), config, width, height)?;
            renderer.render(1)
        };
        require_gpu!(scene.renderer(&config(true)));
        let without = draw(false).expect("picture without occlusion");
        let with = draw(true).expect("picture with occlusion");
        let pixel = |point| scene.pixel(point, width, height);
        let drop = |point: Vec3| {
            let (x, y) = pixel(point);
            let value = |image: &image::RgbaImage| f32::from(image.get_pixel(x, y).0[1]);
            value(&without) - value(&with)
        };
        let (corner, open) = (
            drop(Vec3::new(0.0, 0.0, -0.95)),
            drop(Vec3::new(0.0, 0.0, 0.3)),
        );
        assert!(
            corner >= 5.0 && open.abs() < 4.0,
            "{width}x{height} at scale {scale}: corner loses {corner}, open floor {open}"
        );
        // The last row and column are covered too.
        let edge = |x: u32, y: u32| {
            let value = |image: &image::RgbaImage| image.get_pixel(x, y).0[1];
            value(&without).abs_diff(value(&with))
        };
        assert!(edge(width - 1, height - 1) < 8, "the last pixel is wrong");
    }
}

/// The part of the surroundings that the engine finds free, for each point.
/// The only light is a sky that is the same everywhere.
fn visible(scene: &mut TestScene, points: &[Vec3]) -> Option<Vec<f32>> {
    // Without any light, the engine adds one of its own.
    scene.sun(sun_light().with_intensity(0.0));
    let draw = |ssao| {
        let mut config = with_settings(ssao, QualityTier::High.ssao_settings());
        config.debug.uniform_sky = Some(1.0);
        let mut renderer = scene.renderer(&config)?;
        renderer.world_mut().insert_resource(AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.0,
        });
        let image = renderer.render_hdr(1).expect("frame should render");
        let light = |point: &Vec3| {
            let (x, y) = scene.pixel(*point, WIDTH, HEIGHT);
            image.get_pixel(x, y).0[1]
        };
        Some(points.iter().map(light).collect::<Vec<_>>())
    };
    let (with, without) = (draw(true)?, draw(false)?);
    let parts = with.iter().zip(&without);
    Some(parts.map(|(with, without)| with / without).collect())
}

// REQ-RND-017, criterion 2
#[test]
fn a_corner_is_as_dark_as_it_should_be() {
    let mut scene = TestScene::with_floor(Vec3::new(1.4, 1.0, 1.0), Vec3::new(0.0, 0.0, -0.8));
    let wall = matte(0.5, 0.5, 0.5);
    scene.cube(Vec3::new(0.0, 2.0, -1.5), Vec3::new(12.0, 4.0, 1.0), wall);

    // Distances from the wall, in units of the radius. From above, the directions
    // that the wall closes are the part of a circle beyond a straight line.
    let distances = [0.2_f32, 0.4, 0.6, 0.8, 1.5];
    let points = distances.map(|h| Vec3::new(0.0, 0.0, -1.0 + h * DEFAULT_SSAO_RADIUS));
    let found = require_gpu!(visible(&mut scene, &points));
    for (h, found) in distances.into_iter().zip(found) {
        let h = h.min(1.0);
        let closed = (h.acos() - h * (1.0 - h * h).sqrt()) / std::f32::consts::PI;
        assert!(
            (found - (1.0 - closed)).abs() < 0.05,
            "{found} is free at {h} radii from the wall, and not {}",
            1.0 - closed
        );
    }
}

#[test]
fn light_passes_behind_thin_things() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 3.0), Vec3::ZERO);
    let grey = matte(0.5, 0.5, 0.5);
    scene.cube(
        Vec3::new(0.0, 0.0, -0.5),
        Vec3::new(8.0, 8.0, 1.0),
        grey.clone(),
    );
    // A bar of 3 cm, 25 cm in front of a wall. It hides few directions.
    scene.cube(Vec3::new(0.0, 0.0, 0.25), Vec3::new(0.03, 8.0, 0.03), grey);
    let points: Vec<_> = [0.06, 0.1, 0.15, 0.2]
        .map(|x| Vec3::new(x, 0.0, 0.0))
        .into();
    let found = require_gpu!(visible(&mut scene, &points));
    for (point, found) in points.iter().zip(found) {
        assert!(
            found > 0.85,
            "only {found} is free at {} m from the bar",
            point.x
        );
    }
}
