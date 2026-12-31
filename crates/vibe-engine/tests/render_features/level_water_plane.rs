//! REQ-RND-093 and REQ-RND-163: which parts of the entity are the water. It is one plane, the
//! same for every view, and it follows the entity (ADR-0231).
use crate::common::*;
use crate::level_water_marks::two_heights;
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Mesh, RenderConfig, Surface, Transparent, WaterDepth,
    WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

const BOTH: [Surface; 2] = [Surface::Deferred, Surface::Forward];

fn config(surface: Surface) -> RenderConfig {
    let mut config = RenderConfig {
        surface,
        water_reflection: WaterReflection::SkyAndProbes,
        ..Default::default()
    };
    cast_shadows(&mut config);
    config.debug.uniform_sky = Some(0.);
    config
}

/// What the mesh of two level grids is: the left one at 0 and the right one at 0.5.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sheet {
    Ground,
    Water,
    WaterOverABed,
}

/// The mesh over a plane at −1, below a sun that lays the shadow of the right grid beside it.
fn over_a_plane(eye: Vec3, target: Vec3, kind: Sheet) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    let plane = scene.doc.spawn_plane().scale(40., 1., 40.);
    let plane = plane.position(0., -1., 0.);
    plane.material(matte(0.5, 0.5, 0.5)).build();
    let sheet = scene.doc.spawn("Sheet").mesh_asset(&two_heights());
    let sheet = sheet.material(matte(0.5, 0.5, 0.5));
    let still = LevelWater { ripples: 0. };
    match kind {
        Sheet::Ground => sheet,
        Sheet::Water => sheet.component("LevelWater", &still),
        Sheet::WaterOverABed => sheet
            .component("LevelWater", &still)
            .component("WaterDepth", &WaterDepth::default()),
    }
    .build();
    let down = Vec3::new(1., -0.7, 0.).normalize();
    let sun = DirectionalLight::new(down, Vec3::ONE).with_intensity(3.);
    scene.sun(sun.with_shadows(true));
    scene
}

fn light_at(renderer: &mut HeadlessRenderer, scene: &TestScene, place: Vec3) -> Vec3 {
    let picture = renderer.render_hdr(4).expect("a picture");
    let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
    let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
    assert!(light.is_finite(), "a light of {light} at {place}");
    light
}

// The water is the left grid. The right one keeps its light, its depth and its shadow.
#[test]
fn req_rnd_163_a_second_height_keeps_its_light_its_depth_and_its_shadow() {
    const ON_IT: Vec3 = Vec3::new(2., 0.5, 0.);
    const IN_ITS_SHADOW: Vec3 = Vec3::new(5.2, -1., 0.);
    const IN_THE_SUN: Vec3 = Vec3::new(6.2, -1., 0.);
    for surface in BOTH {
        for transparent in [Transparent::None, Transparent::default()] {
            let config = RenderConfig {
                transparent,
                ..config(surface)
            };
            let seen = |kind| {
                let (eye, target) = (Vec3::new(5.5, 6., 8.), Vec3::new(1.5, 0., 0.));
                let scene = over_a_plane(eye, target, kind);
                let mut renderer = scene.renderer(&config)?;
                let places = [ON_IT, IN_ITS_SHADOW, IN_THE_SUN];
                let light = places.map(|place| light_at(&mut renderer, &scene, place).x);
                let (x, y) = scene.pixel(ON_IT, WIDTH, HEIGHT);
                let depth = renderer.depth().expect("the depth");
                Some((light, depth[(y * WIDTH + x) as usize]))
            };
            let (light, depth) = require_gpu!(seen(Sheet::WaterOverABed));
            let (ground, on_ground) = seen(Sheet::Ground).expect("same GPU");
            println!("{surface:?} {transparent:?}: {light:?} at a depth of {depth}");
            println!("  as ground {ground:?} at {on_ground}");
            assert!(ground[0] > 0.1 && ground[2] > 2. * ground[1], "no shadow");
            assert!(
                (depth - on_ground).abs() < 1e-5,
                "the depth of what is below"
            );
            for (light, ground) in light.iter().zip(ground) {
                assert!((light - ground).abs() < 0.01, "{surface:?}: other light");
            }
        }
    }
}

// Seen without the left grid, the right one was the first height in the picture.
#[test]
fn req_rnd_093_no_view_makes_another_part_the_water() {
    const ON_IT: Vec3 = Vec3::new(3.2, 0.5, 0.);
    for surface in BOTH {
        let light = |kind| {
            // The nearest point of the left grid is behind the camera.
            let eye = Vec3::new(0.8, 1.5, 0.);
            assert!((Vec3::new(-0.15, 0., 0.) - eye).dot(ON_IT - eye) < 0.);
            let scene = over_a_plane(eye, ON_IT, kind);
            let mut renderer = scene.renderer(&config(surface))?;
            Some(light_at(&mut renderer, &scene, ON_IT))
        };
        let ground = require_gpu!(light(Sheet::Ground));
        assert!(ground.min_element() > 0.05, "no light on the ground");
        for kind in [Sheet::Water, Sheet::WaterOverABed] {
            let part = light(kind).expect("same GPU");
            println!("{surface:?}: {part} on a part of {kind:?}, {ground} on ground");
            assert!((part - ground).abs().max_element() < 1e-4);
        }
    }
}

// A sheet is water while it is level, whatever it was in the frame before.
#[test]
fn req_rnd_163_a_sheet_that_is_turned_is_what_it_is_from_the_start() {
    const TILT: f32 = 0.15;
    for surface in BOTH {
        let mut scene = TestScene::new(Vec3::new(0., 3., 5.), Vec3::ZERO);
        let bed = scene.doc.spawn_plane().scale(40., 1., 40.);
        let bed = bed.position(0., -0.4, 0.);
        bed.material(matte(0.65, 0.65, 0.65)).build();
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(3.));
        let seen = |tilts: &[f32]| {
            let mut renderer = scene.renderer(&config(surface))?;
            let place = |tilt: f32| {
                let place = Transform::from_scale(Vec3::new(20., 1., 20.));
                place.with_rotation(Quat::from_rotation_x(tilt))
            };
            let depth = WaterDepth {
                deepest: 0.5,
                ..Default::default()
            };
            let water = (LevelWater { ripples: 0. }, depth);
            let sheet = (place(tilts[0]), Mesh::plane(), matte(0., 0., 0.), water.0);
            let sheet = renderer.world_mut().spawn(sheet);
            renderer.world_mut().insert(sheet, (water.1,));
            let mut light = Vec3::ZERO;
            for tilt in tilts {
                renderer.world_mut().insert(sheet, (place(*tilt),));
                light = light_at(&mut renderer, &scene, Vec3::ZERO);
            }
            let (x, y) = scene.pixel(Vec3::ZERO, WIDTH, HEIGHT);
            let depth = renderer.depth().expect("the depth");
            Some((light, depth[(y * WIDTH + x) as usize]))
        };
        let level = require_gpu!(seen(&[0.]));
        let tilted = seen(&[TILT]).expect("same GPU");
        assert!(level.0.x > 0.1 && tilted.0.x < 0.05, "no bed below water");
        for (tilts, fresh) in [([TILT, 0.], level), ([0., TILT], tilted)] {
            let warm = seen(&tilts).expect("same GPU");
            println!("{surface:?} {tilts:?}: {warm:?}, from the start {fresh:?}");
            assert!((warm.0 - fresh.0).abs().max_element() < 1e-3);
            assert!((warm.1 - fresh.1).abs() < 1e-6, "the depth stayed behind");
        }
    }
}
