//! Many lamps: solid and transparent objects, and indirect light (REQ-RND-024).

use crate::common::*;
use crate::indirect_light::{renderer, room, FLOOR, SETTLED};
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{AmbientLight, PointLight, RenderConfig, SpotLight, Surface};
use vibe_engine::scene::SceneBuilderExt;

const COLORS: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// A floor that fills the picture, under 1,024 lamps of three colours and nothing else that
/// gives light. Half of them are spot lights.
fn floor_under_lamps(alpha: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 8.0, 14.0), Vec3::new(0.0, 0.0, 2.0));
    let mut material = matte(0.8, 0.8, 0.8);
    material.base_color.w = alpha;
    let floor = scene.doc.spawn_plane().scale(200.0, 1.0, 200.0);
    floor.material(material).build();
    for i in 0..1024 {
        let (column, row) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 23.5);
        let place = Vec3::new(column, 0.5 + (i % 5) as f32 * 0.3, row);
        let lamp = scene.doc.spawn("Lamp").position_vec(place);
        let color = COLORS[i % 3];
        let _ = if i % 2 == 0 {
            let point = PointLight::new(color, 2.5).with_intensity(2.0);
            lamp.component("PointLight", &point).build()
        } else {
            let spot = SpotLight::new(Vec3::NEG_Y, color, 2.5, 0.8).with_intensity(2.0);
            lamp.component("SpotLight", &spot).build()
        };
    }
    scene
}

// REQ-RND-024, criterion 3. That the shader of both reads lamps only through the lists is
// checked in `pbr/surface_shader.rs` of the renderer.
#[test]
fn req_rnd_024_solid_and_transparent_objects_get_the_light_of_the_same_lamps() {
    // A power of two, so that half the light is exact.
    const ALPHA: f32 = 0.5;
    let shoot = |alpha: f32, surface: Surface| {
        let mut config = RenderConfig {
            surface,
            ..Default::default()
        };
        config.debug.uniform_sky = Some(0.0);
        let mut renderer = floor_under_lamps(alpha).renderer(&config)?;
        renderer.world_mut().insert_resource(AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.0,
        });
        Some(renderer.render_hdr(1).expect("a frame should render"))
    };
    let transparent = require_gpu!(shoot(ALPHA, Surface::Forward));
    for surface in [Surface::Forward, Surface::Deferred] {
        let solid = shoot(1.0, surface).expect("there is a GPU");
        let (mut lit, mut largest, mut brightest) = (0, 0.0_f32, 0.0_f32);
        for (solid, transparent) in solid.pixels().zip(transparent.pixels()) {
            for (solid, transparent) in solid.0.into_iter().zip(transparent.0).take(3) {
                lit += usize::from(solid > 0.01);
                brightest = brightest.max(solid);
                largest = largest.max((solid * ALPHA - transparent).abs());
            }
        }
        assert!(lit > 100_000, "{surface:?}: only {lit} values are lit");
        // The G-buffer rounds the roughness and the normal, which is half a percent of the
        // brightest light. A lamp that is missing would be a large part of it.
        let limit = match surface {
            Surface::Forward => 0.0,
            Surface::Deferred => 0.01 * brightest,
        };
        assert!(
            largest <= limit + 1e-6,
            "{surface:?}: the light differs by {largest}"
        );
    }
}

// REQ-RND-024, criterion 5
#[test]
fn req_rnd_024_indirect_light_takes_every_one_of_many_lamps_into_account() {
    // Lamps under the ceiling that shine up only, so that the floor gets light that bounces.
    // A ray looks at 64 of them. The first 64 are red, the next ones green and the last ones
    // blue, so light that is missing from a part of them has a colour.
    const EACH: usize = 64;
    const INTENSITY: f32 = 60.0;
    let mut scene = room(&matte(0.7, 0.7, 0.7), false);
    scene.target = FLOOR;
    let mean = |lamps: &[(Vec3, f32)]| {
        let mut renderer = renderer(&scene, true, 0.0)?;
        for (color, intensity) in lamps {
            let lamp = SpotLight::new(Vec3::Y, *color, 10.0, 1.2).with_intensity(*intensity);
            let place = Transform::from_position(Vec3::new(0.0, 2.0, 0.0));
            renderer.world_mut().spawn((place, lamp));
        }
        renderer.run(3 * SETTLED).expect("frames should render");
        let picture = renderer.render_hdr(1).expect("a frame should render");
        // The lower half shows the floor and the lower part of the walls.
        let below = picture
            .enumerate_pixels()
            .filter(|(_, y, _)| *y >= HEIGHT / 2);
        let sum: Vec3 = below.map(|(.., pixel)| Vec3::from_slice(&pixel.0)).sum();
        Some(sum / (WIDTH * HEIGHT / 2) as f32)
    };
    let one = require_gpu!(mean(&[(Vec3::ONE, INTENSITY)]));
    let lamps = COLORS.map(|color| [(color, INTENSITY / EACH as f32); EACH]);
    let many = mean(&lamps.concat()).expect("there is a GPU");
    assert!(one.min_element() > 0.1, "one lamp gives {one}");
    // The rays choose their lamps by chance. From frame to frame, a colour was off by up to 4%
    // on an RTX 2080 Super, and without the lamps of one colour it would be off by 100%.
    let difference = (many / one - 1.0).abs().max_element();
    assert!(difference < 0.1, "{many} from many lamps, {one} from one");
}
