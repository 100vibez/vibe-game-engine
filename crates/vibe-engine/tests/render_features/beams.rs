//! The edges of the shadows of the sun in the fog (REQ-RND-094, ADR-0190).

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, LitAir, Mesh, QualityTier, RenderConfig, SunShadows,
};

const DENSITY: f32 = 0.08;
/// The black wall behind the scene.
const WALL: f32 = 20.0;
/// The roof covers all that is this far to the right of the camera, and more.
const EDGE: f32 = 1.5;

/// The roof, the fog and a sun at the zenith, before a black wall.
fn beside_a_roof() -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lit_air: LitAir::Volume,
        ..screen_effects(false)
    };
    config.debug.uniform_sky = Some(0.0);
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.exposed(0.0);
    let mut renderer = scene.renderer(&config)?;
    let world = renderer.world_mut();
    world.insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    world.spawn((FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [1.0, 1.0, 1.0],
        density: DENSITY,
        height_falloff: 0.0,
        anisotropy: 0.0,
        ..FogSettings::default()
    },));
    let sun = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(20.0);
    world.spawn((sun.with_shadows(true),));
    let wall = (Vec3::Z * -(WALL + 0.5), Vec3::new(80.0, 80.0, 1.0));
    let roof = (
        Vec3::new(EDGE + 20.0, 6.0, -10.0),
        Vec3::new(40.0, 0.5, 60.0),
    );
    for (place, size) in [wall, roof] {
        let place = Transform::from_position(place).with_scale(size);
        world.spawn((place, Mesh::cube(), matte(0.0, 0.0, 0.0)));
    }
    Some(renderer)
}

/// Light as a screen shows it, from 0 to 255, with 1 at a middle grey.
fn shown(light: f32) -> f32 {
    255.0 * (0.18 * light).max(0.0).powf(1.0 / 2.2)
}

/// Criterion 10: a roof keeps the sun from all air to the right of a line. Each ray of the view
/// goes through lit air up to that line, so its light is known, and it changes evenly from one
/// column of the picture to the next.
#[test]
fn req_rnd_094_the_edge_of_a_shadow_in_the_air_has_no_stripes() {
    let mut renderer = require_gpu!(beside_a_roof());
    renderer.run(4).expect("frames should render");
    let light = renderer.render_hdr(1).expect("a frame should render");
    let at = |x: u32| light.get_pixel(x, HEIGHT / 2).0[0];
    // The view is 60 degrees high. Half of the picture in x, at 1 m before the camera.
    let half = 30.0_f32.to_radians().tan() * WIDTH as f32 / HEIGHT as f32;
    let hidden = |way: f32| 1.0 - (-DENSITY * way).exp();
    let open = at(4) / hidden(WALL * (1.0 + half * half).sqrt());
    let mut errors = Vec::new();
    for x in WIDTH / 2..WIDTH - 4 {
        let aside = ((x as f32 + 0.5) / WIDTH as f32 * 2.0 - 1.0) * half;
        let depth = WALL.min(EDGE / aside);
        let right = hidden(depth * (1.0 + aside * aside).sqrt());
        errors.push(shown(at(x) / open) - shown(right));
    }
    let largest = errors.iter().fold(0.0, |most: f32, e| most.max(e.abs()));
    let steps = errors.windows(2).map(|two| (two[1] - two[0]).abs());
    let step = steps.fold(0.0, f32::max);
    println!("largest error {largest} of 255, largest step between columns {step}");
    assert!(largest < 2.0, "{largest}");
    assert!(step < 1.0, "{step}");
}

/// The largest difference of a pixel between two pictures, with `open` at a middle grey.
fn apart(a: &[f32], b: &[f32], open: f32) -> f32 {
    let differ = |(a, b): (&f32, &f32)| (shown(a / open) - shown(b / open)).abs();
    a.iter().zip(b).map(differ).fold(0.0, f32::max)
}

/// Criterion 11: the air behind a surface is not filled. A pillar near the camera uncovers some in
/// each step to the side, and all of it when it goes away. That air is right in its first frame.
#[test]
fn req_rnd_094_air_that_comes_into_view_is_right_at_once() {
    let mut renderer = require_gpu!(beside_a_roof());
    let black = matte(0.0, 0.0, 0.0);
    let place =
        Transform::from_position(Vec3::new(0.3, 0.0, -1.2)).with_scale(Vec3::new(0.6, 4.0, 0.2));
    let world = renderer.world_mut();
    let pillar = world.spawn((place, Mesh::cube(), black));
    renderer.run(4).expect("frames should render");
    let picture = |renderer: &mut HeadlessRenderer| -> Vec<f32> {
        let light = renderer.render_hdr(1).expect("a frame should render");
        light.pixels().map(|pixel| pixel.0[0]).collect()
    };
    let mut before = picture(&mut renderer);
    let open = before.iter().copied().fold(0.0, f32::max);
    for step in 1..=12 {
        renderer.move_camera(Vec3::X * 0.1 * step.min(11) as f32, Quat::IDENTITY);
        if step == 12 {
            renderer.world_mut().despawn(pillar);
        }
        let first = picture(&mut renderer);
        renderer.run(3).expect("frames should render");
        let later = picture(&mut renderer);
        let (uncovered, wrong) = (apart(&first, &before, open), apart(&first, &later, open));
        println!("step {step}: uncovers {uncovered} of 255, wrong by {wrong}");
        assert!(uncovered > 10.0, "nothing came into view: {uncovered}");
        assert!(wrong < 0.5, "step {step}: {wrong}");
        before = later;
    }
}
