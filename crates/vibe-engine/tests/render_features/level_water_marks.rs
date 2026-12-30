//! REQ-RND-093, criterion 6: which pixels the pass of level water lights, and that no other pass
//! does (ADR-0231, issue #1711).
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, QualityTier, Reflections, RenderConfig, Surface,
    WaterDepth,
};
use vibe_engine::scene::SceneBuilderExt;

const BOTH: [Surface; 2] = [Surface::Deferred, Surface::Forward];

fn config(surface: Surface) -> RenderConfig {
    let mut config = RenderConfig {
        surface,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.);
    config
}

fn light_at(renderer: &mut HeadlessRenderer, scene: &TestScene, places: &[Vec3]) -> Vec<Vec3> {
    let picture = renderer.render_hdr(3).expect("a picture");
    let light = places.iter().map(|place| {
        let (x, y) = scene.pixel(*place, WIDTH, HEIGHT);
        let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
        assert!(light.is_finite(), "a light of {light} at {place}");
        light
    });
    light.collect()
}

/// One mesh of two level grids of 65 x 65 cells: the left one at 0 and the right one at 0.5.
/// Its 16,900 triangles are more than one piece of a mesh holds, so it is drawn in pieces.
fn two_heights() -> String {
    const CELLS: u32 = 65;
    let (mut places, mut indices) = (Vec::new(), Vec::<u32>::new());
    for (left, height) in [(-4_f32, 0_f32), (0.15, 0.5)] {
        let first = places.len() as u32;
        for row in 0..=CELLS {
            for column in 0..=CELLS {
                let part = |cell: u32| cell as f32 / CELLS as f32;
                places.push([left + 3.85 * part(column), height, 4. * part(row) - 2.]);
            }
        }
        for cell in 0..CELLS * CELLS {
            let corner = first + cell / CELLS * (CELLS + 1) + cell % CELLS;
            let below = corner + CELLS + 1;
            indices.extend([corner, below, corner + 1, corner + 1, below, below + 1]);
        }
    }
    let count = places.len();
    let floats = places.iter().flatten().copied();
    let floats = floats.chain((0..count).flat_map(|_| [0., 1., 0.]));
    let mut bytes: Vec<u8> = floats.flat_map(f32::to_le_bytes).collect();
    bytes.extend(indices.iter().flat_map(|index| index.to_le_bytes()));
    let (attribute, all) = (count * 12, indices.len());
    let model = serde_json::json!({
        "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [
            { "attributes": { "POSITION": 0, "NORMAL": 1 }, "indices": 2 }] }],
        "buffers": [{ "uri": "two_heights.bin", "byteLength": bytes.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": attribute },
            { "buffer": 0, "byteOffset": attribute, "byteLength": attribute },
            { "buffer": 0, "byteOffset": 2 * attribute, "byteLength": all * 4 }],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3",
              "min": [-4., 0., -2.], "max": [4., 0.5, 2.] },
            { "bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5125, "count": all, "type": "SCALAR" }]
    });
    crate::models::write_file("two_heights.bin", &bytes);
    let path = crate::models::write_file("two_heights.gltf", model.to_string().as_bytes());
    path.to_string_lossy().into_owned()
}

// The pieces of a mesh share one row of the table of objects. The upper grid is no water, and
// without any light it was black.
#[test]
fn req_rnd_093_a_second_height_of_the_water_is_an_ordinary_surface() {
    let model = two_heights();
    let grid = |left: f32, height: f32| {
        let step =
            move |i: i32| Vec3::new(left + 0.4 * (i % 9) as f32, height, 0.4 * (i / 9) as f32);
        (0..45)
            .map(move |i| step(i) + Vec3::new(0.3, 0., -1.))
            .collect::<Vec<_>>()
    };
    let (lower, upper) = (grid(-4., 0.), grid(0.15, 0.5));
    for surface in BOTH {
        let light = |is_water: bool| {
            let mut scene = TestScene::new(Vec3::new(0., 5., 8.), Vec3::ZERO);
            let sheet = scene.doc.spawn("Sheet").mesh_asset(&model);
            let sheet = sheet.material(matte(0.5, 0.5, 0.5));
            if is_water {
                sheet.component("LevelWater", &LevelWater { ripples: 0. })
            } else {
                sheet
            }
            .build();
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE));
            let mut renderer = scene.renderer(&config(surface))?;
            let at = |places| light_at(&mut renderer, &scene, places);
            Some([&lower, &upper].map(|places| places.as_slice()).map(at))
        };
        let [water, above] = require_gpu!(light(true));
        let [ground, above_ground] = light(false).expect("same GPU");
        println!("{surface:?}: water {}, above it {}", water[20], above[20]);
        println!("  ground {}, above it {}", ground[20], above_ground[20]);
        assert!(above_ground.iter().all(|light| light.min_element() > 0.05));
        assert!(water.iter().zip(&ground).all(|(a, b)| a != b), "no water");
        assert!(above == above_ground, "{surface:?}: the upper grid changes");
    }
}

// Over a bed the pieces are seen through. The upper grid stays a surface that is lit.
#[test]
fn req_rnd_163_a_second_height_of_water_with_a_bed_is_an_ordinary_surface() {
    let model = two_heights();
    let above = [Vec3::new(1., 0.5, 0.), Vec3::new(3., 0.5, 1.)];
    for surface in BOTH {
        let light = |is_water: bool| {
            let mut scene = TestScene::new(Vec3::new(0., 5., 8.), Vec3::ZERO);
            let sheet = scene.doc.spawn("Sheet").mesh_asset(&model);
            let sheet = sheet.material(matte(0.5, 0.5, 0.5));
            if is_water {
                let water = sheet.component("LevelWater", &LevelWater { ripples: 0. });
                water.component("WaterDepth", &WaterDepth::default())
            } else {
                sheet
            }
            .build();
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE));
            Some(light_at(
                &mut scene.renderer(&config(surface))?,
                &scene,
                &above,
            ))
        };
        let water = require_gpu!(light(true));
        let ground = light(false).expect("same GPU");
        println!("{surface:?}: above water with a bed {water:?}, on ground {ground:?}");
        for (water, ground) in water.iter().zip(&ground) {
            assert!(ground.min_element() > 0.05);
            assert!((*water / *ground - 1.).abs().max_element() < 0.02);
        }
    }
}

// What the solid surfaces leave under the water is drawn over, so nobody sees it in the picture.
#[test]
fn req_rnd_093_no_pass_before_the_water_lights_it() {
    let places = [Vec3::ZERO, Vec3::new(1.5, 0., 0.5)];
    for surface in BOTH {
        let light = |is_water: bool, water_unlit: bool| {
            let mut scene = TestScene::new(Vec3::new(0., 4., 5.), Vec3::ZERO);
            let sheet = scene.doc.spawn_plane().scale(20., 1., 20.);
            let sheet = sheet.material(matte(0.5, 0.5, 0.5));
            if is_water {
                sheet.component("LevelWater", &LevelWater { ripples: 0. })
            } else {
                sheet
            }
            .build();
            // With the water alone the pass of the solid surfaces ends before it lights anything.
            scene.cube(Vec3::new(-2., 0.5, 0.), Vec3::ONE, matte(0.5, 0.5, 0.5));
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE));
            let mut config = config(surface);
            config.debug.water_unlit = water_unlit;
            Some(light_at(&mut scene.renderer(&config)?, &scene, &places))
        };
        let before = require_gpu!(light(true, true));
        let ground = light(false, true).expect("same GPU");
        let water = light(true, false).expect("same GPU");
        println!("{surface:?}: {before:?} before the water, {ground:?} on ground, {water:?}");
        assert!(ground
            .iter()
            .chain(&water)
            .all(|light| light.min_element() > 0.05));
        assert!(before.iter().all(|light| *light == Vec3::ZERO), "lit twice");
    }
}

// Over a bed the pass blends the water. Drawn by another pass as well, it would lie there twice.
#[test]
fn req_rnd_163_no_other_pass_draws_the_water_over_its_bed() {
    for surface in BOTH {
        let picture = |has_sheet: bool, water_unlit: bool| {
            let mut scene = TestScene::new(Vec3::new(0., 4., 5.), Vec3::ZERO);
            let bed = scene.doc.spawn_plane().scale(40., 1., 40.);
            let bed = bed.position(0., -1., 0.);
            bed.material(matte(0.5, 0.4, 0.3)).build();
            if has_sheet {
                let sheet = scene.doc.spawn_plane().scale(20., 1., 20.);
                let sheet = sheet.material(matte(0.1, 0.5, 0.5));
                let sheet = sheet.component("LevelWater", &LevelWater { ripples: 0. });
                sheet
                    .component("WaterDepth", &WaterDepth::default())
                    .build();
            }
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_shadows(true));
            let mut config = config(surface);
            config.debug.water_unlit = water_unlit;
            let picture = scene.renderer(&config)?.render_hdr(3).expect("a picture");
            Some(picture.into_raw())
        };
        let bed = require_gpu!(picture(false, false));
        assert!(bed.iter().all(|value| value.is_finite()));
        // Not `assert_eq!`, which would print every value.
        let before = picture(true, true).expect("same GPU");
        assert!(before == bed, "{surface:?}: something else draws the water");
        let water = picture(true, false).expect("same GPU");
        assert!(water != bed, "{surface:?}: there is no water");
    }
}

// The mark of the water in the G-buffer is no value that a material can have.
#[test]
fn req_rnd_093_a_material_with_any_glow_is_not_taken_for_water() {
    for surface in BOTH {
        let light = |glow: Vec3| {
            let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
            let mut white = Material {
                emissive: glow,
                emissive_intensity: 1.,
                ..matte(0.8, 0.8, 0.8)
            };
            white.roughness = 1.;
            scene.cube(Vec3::ZERO, Vec3::ONE, white);
            scene.sun(DirectionalLight::new(
                Vec3::new(0.2, -1., -1.).normalize(),
                Vec3::ONE,
            ));
            let mut renderer = scene.renderer(&config(surface))?;
            Some(light_at(&mut renderer, &scene, &[Vec3::new(0., 0., 0.5)])[0])
        };
        for red in [-0.001, -1., -32.] {
            let seen = require_gpu!(light(Vec3::new(red, 0.6, 0.1)));
            let without = light(Vec3::new(0., 0.6, 0.1)).expect("same GPU");
            println!("{surface:?}: {seen} with a red of {red}, {without} without");
            assert!(seen.y > 0.5 && (seen.y - without.y).abs() < 0.01);
        }
    }
}

/// A smooth sheet over a mirror, before a white wall. It is ground, or water, or water over a bed.
fn sheet_before_a_wall(water: Option<Option<WaterDepth>>) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
    let sheet = scene.doc.spawn_plane().scale(20., 1., 20.);
    let sheet = sheet.material(Material {
        roughness: 0.1,
        ..matte(0.2, 0.2, 0.2)
    });
    let sheet = match &water {
        Some(_) => sheet.component("LevelWater", &LevelWater { ripples: 0. }),
        None => sheet,
    };
    match water.flatten() {
        Some(depth) => sheet.component("WaterDepth", &depth),
        None => sheet,
    }
    .build();
    let bed = scene.doc.spawn_plane().scale(20., 1., 20.);
    let bed = bed.position(0., -0.5, 0.);
    bed.material(mirror(Vec3::ONE)).build();
    let wall = Vec3::new(12., 4., 1.);
    scene.cube(Vec3::new(0., 2., -2.5), wall, matte(0.8, 0.8, 0.8));
    let down = Vec3::new(0., -1., -1.).normalize();
    scene.sun(DirectionalLight::new(down, Vec3::ONE));
    scene
}

// The water has the greatest roughness, and a game can set the limit of the rays that high.
#[test]
fn req_rnd_093_the_water_sends_no_ray_at_any_limit_of_the_reflections() {
    let place = Vec3::new(0., 0., 0.5);
    for surface in BOTH {
        let hit = |roughness_threshold: f32, water: Option<Option<WaterDepth>>| {
            let scene = sheet_before_a_wall(water);
            let mut config = config(surface);
            let mut rays = QualityTier::High.ssr_settings();
            rays.roughness_threshold = roughness_threshold;
            config.reflections = Reflections::ScreenSpace(rays);
            config.debug.ssr_debug_mode = 1;
            Some(light_at(&mut scene.renderer(&config)?, &scene, &[place])[0].x)
        };
        let ground = require_gpu!(hit(1., None));
        assert!(ground > 0.5, "the mask shows no hit on smooth ground");
        for limit in [0.6, 0.999, 1., 1.01] {
            for depth in [None, Some(WaterDepth::default())] {
                let has_depth = depth.is_some();
                let water = hit(limit, Some(depth)).expect("same GPU");
                println!("{surface:?}: a mask of {water} at {limit}, {ground} on ground");
                assert!(
                    water == 0.,
                    "{surface:?}: a ray at {limit}, a bed: {has_depth}"
                );
            }
        }
    }
}
