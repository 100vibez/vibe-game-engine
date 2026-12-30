//! REQ-RND-093, criterion 6: where level water stands in the frame (ADR-0231, issue #1711).
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::World;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, Mesh, QualityTier, Reflections, RenderConfig, Sprite,
    Surface, WaterDepth, WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

/// A place on the front of a low mirror that stands in still water, and the place on the water
/// that the camera sees in it there.
const ON_THE_MIRROR: Vec3 = Vec3::new(0., 0.6, -3.);
const ON_THE_WATER: Vec3 = Vec3::ZERO;

/// Behind the mirror a cube glows. The water shows it at [`ON_THE_WATER`], and the mirror looks
/// away from it.
fn mirror_in_the_water(glow: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::new(0., 0.5, 0.));
    let dark = Material {
        roughness: 0.1,
        ..matte(0.01, 0.01, 0.01)
    };
    let plane = scene.doc.spawn_plane().scale(40., 1., 40.).material(dark);
    let still = LevelWater { ripples: 0. };
    plane.component("LevelWater", &still).build();
    scene.cube(
        Vec3::new(0., 0.5, -3.5),
        Vec3::new(6., 1., 1.),
        mirror(Vec3::ONE),
    );
    scene.cube(
        Vec3::new(0., 3., -6.5),
        Vec3::new(2., 1.6, 1.),
        glowing(Vec3::X, glow),
    );
    let light = DirectionalLight::new(Vec3::new(-0.3, -1., -0.4).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(1.));
    scene
}

// The reflections on the screen take the picture that is there. Water that came after them was
// missing in it, and other surfaces mirrored what was drawn under it.
#[test]
fn req_rnd_093_a_mirror_beside_the_water_shows_the_finished_water() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = RenderConfig {
            surface,
            reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
            ..Default::default()
        };
        let light = |glow| {
            let scene = mirror_in_the_water(glow);
            let mut renderer = scene.renderer(&config)?;
            let picture = renderer.render_hdr(8).expect("a picture");
            Some([ON_THE_WATER, ON_THE_MIRROR].map(|place| {
                let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
                let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
                assert!(light.is_finite(), "a light of {light} at {place}");
                light
            }))
        };
        let dark = require_gpu!(light(0.));
        let lit = light(24.).expect("same GPU");
        let [water, mirrored] = [0, 1].map(|i| (lit[i] - dark[i]).x);
        println!(
            "{surface:?}: the cube adds {water:.3} to the water and {mirrored:.3} to the mirror"
        );
        assert!(water > 0.2, "the water does not show the cube");
        assert!(
            (mirrored / water - 1.).abs() < 0.25,
            "the mirror shows {mirrored} of the water's {water}"
        );
    }
}

/// What stands between the camera and the place that [`seen_through`] looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Before {
    Nothing,
    /// A blended pane that lets half of the light through.
    Glass,
    /// A sprite that lets half of the light through, as smoke and particles have.
    Sprite,
}

/// Water that mirrors a bright cube at the middle of the picture, or a bright wall there.
fn bright_place(is_water: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
    let plane = scene.doc.spawn_plane().scale(40., 1., 40.);
    if is_water {
        let still = LevelWater { ripples: 0. };
        let plane = plane.material(matte(0., 0., 0.));
        plane.component("LevelWater", &still).build();
        let lamp = glowing(Vec3::ONE, 24.);
        scene.cube(Vec3::new(0., 3., -6.5), Vec3::new(4., 3., 1.), lamp);
    } else {
        plane.material(glowing(Vec3::ONE, 0.6)).build();
    }
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
    scene
}

/// Puts a thing halfway between the camera and the middle of [`bright_place`]. It is black, so
/// that it only takes light away.
fn put(before: Before, world: &mut World) {
    let half = Vec4::new(0., 0., 0., 0.5);
    let mut there = Transform::from_position(Vec3::new(0., 1., 2.));
    match before {
        Before::Nothing => {}
        Before::Glass => {
            there.scale = Vec3::new(1.5, 1.5, 0.01);
            let pane = Material {
                base_color: half,
                roughness: 1.,
                ..Default::default()
            };
            world.spawn((there, Mesh::cube(), pane));
        }
        Before::Sprite => {
            there.scale = Vec3::splat(400.);
            let sprite = Sprite {
                color: half.to_array(),
                ..Default::default()
            };
            world.spawn((there, sprite));
        }
    }
}

/// The light at the middle of the picture with something before it.
fn seen_through(before: Before, is_water: bool) -> Option<f32> {
    let scene = bright_place(is_water);
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.);
    let mut renderer = scene.renderer(&config)?;
    put(before, renderer.world_mut());
    let picture = renderer.render_hdr(4).expect("a picture");
    let (x, y) = scene.pixel(Vec3::ZERO, WIDTH, HEIGHT);
    let light = picture.get_pixel(x, y).0[1];
    assert!(light.is_finite() && light > 0.01, "a light of {light}");
    Some(light)
}

// ADR-0231: the water is there before all that is blended over it.
#[test]
fn req_rnd_093_what_stands_before_the_water_takes_as_much_light_as_before_a_wall() {
    let water = require_gpu!(seen_through(Before::Nothing, true));
    let wall = seen_through(Before::Nothing, false).expect("same GPU");
    for before in [Before::Glass, Before::Sprite] {
        let left = |is_water, all| seen_through(before, is_water).expect("same GPU") / all;
        let (on_water, on_wall) = (left(true, water), left(false, wall));
        println!("{before:?}: {on_water:.3} of the light is left before water, {on_wall:.3} before a wall");
        assert!((0.2..0.8).contains(&on_wall), "{before:?} is not there");
        assert!((on_water - on_wall).abs() < 0.03, "{before:?} differs");
    }
}

/// All values of a picture.
fn values(scene: &TestScene, config: &RenderConfig) -> Option<Vec<f32>> {
    let picture = scene.renderer(config)?.render_hdr(3).expect("a picture");
    Some(picture.into_raw())
}

#[test]
fn req_rnd_093_a_camera_below_the_water_sees_the_scene_without_the_mark() {
    let seen = |surface, marked| {
        let mut scene = TestScene::new(Vec3::new(0., -1., 4.), Vec3::new(0., 0.4, 0.));
        let dark = Material {
            roughness: 0.1,
            ..matte(0.2, 0.3, 0.4)
        };
        // Turned over, so that the camera sees its front.
        let plane = scene.doc.spawn_plane().scale(20., 1., 20.);
        let plane = plane.rotation_euler(std::f32::consts::PI, 0., 0.);
        let plane = plane.material(dark);
        if marked {
            plane.component("LevelWater", &LevelWater { ripples: 1. })
        } else {
            plane
        }
        .build();
        scene.cube(Vec3::ZERO, Vec3::ONE, mirror(Vec3::ONE));
        scene.sun(DirectionalLight::new(Vec3::new(-0.3, -1., -0.4), Vec3::ONE));
        let config = RenderConfig {
            surface,
            ..Default::default()
        };
        values(&scene, &config)
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        let marked = require_gpu!(seen(surface, true));
        assert!(marked.iter().all(|value| value.is_finite()));
        // The middle of the upper edge shows the underside. The fourth value is no light.
        let below = &marked[WIDTH as usize / 2 * 4..][..3];
        println!("{surface:?}: the underside has {below:?}");
        assert!(below.iter().all(|value| *value > 0.01), "a black underside");
        // Not `assert_eq!`, which would print every value.
        let is_same = marked == seen(surface, false).expect("same GPU");
        assert!(is_same, "{surface:?}: the mark changes the picture");
    }
}

/// The strongest waves from high above, or the same ground without water.
fn waves_from_above(surface: Surface, is_water: bool) -> Option<Vec<f32>> {
    let mut scene = TestScene::new(Vec3::new(0., 60., 0.), Vec3::new(0., 0., -1.));
    let plane = scene.doc.spawn_plane().scale(400., 1., 400.);
    let plane = plane.material(matte(0.2, 0.2, 0.2));
    if is_water {
        plane.component("LevelWater", &LevelWater { ripples: 2. })
    } else {
        plane
    }
    .build();
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE));
    let mut config = RenderConfig {
        surface,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(1.);
    values(&scene, &config)
}

// At the sides of the picture some waves look past the edge of the mirrored one. No other pass
// lights the water, so a pixel that was left out would be black.
#[test]
fn req_rnd_093_no_pixel_of_the_water_is_left_without_light() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let water = require_gpu!(waves_from_above(surface, true));
        let darkest = water.chunks(4).map(|p| p[0].min(p[1]).min(p[2]));
        let darkest = darkest.fold(f32::MAX, f32::min);
        let ground = waves_from_above(surface, false).expect("same GPU");
        // `f32::min` leaves out what is no number.
        let finite = |picture: &[f32]| picture.iter().all(|value| value.is_finite());
        assert!(finite(&water) && finite(&ground), "a broken pixel");
        let pairs = water.chunks(4).zip(ground.chunks(4));
        let other = pairs.filter(|(a, b)| (a[0] - b[0]).abs() > 1e-3).count();
        let part = other as f32 / (WIDTH * HEIGHT) as f32;
        println!("{surface:?}: the darkest pixel has {darkest}, {part:.3} are not as on ground");
        assert!(darkest > 0.05);
        assert!(part > 0.9, "this is no water");
    }
}

// The ball around a wide lake reaches far over the camera, so only its box says that it is not
// in the picture.
#[test]
fn req_rnd_093_a_wide_lake_behind_the_camera_draws_no_mirror() {
    let scene = TestScene::with_floor(Vec3::new(0., 2., 6.), Vec3::ZERO);
    let draws = |lake_at: Option<f32>| {
        let mut renderer = scene.renderer(&RenderConfig::default())?;
        if let Some(z) = lake_at {
            let size = Vec3::new(400., 1., 400.);
            let place = Transform::from_xyz(0., 0.01, z).with_scale(size);
            let lake = (
                place,
                Mesh::plane(),
                matte(0., 0., 0.),
                LevelWater::default(),
            );
            renderer.world_mut().spawn(lake);
        }
        renderer.run(4).expect("frames");
        Some(renderer.frame_counts().draw_calls)
    };
    let without = require_gpu!(draws(None));
    let [behind, before] = [220., -180.].map(|z| draws(Some(z)).expect("same GPU"));
    println!("{without} draws, {behind} with a lake behind, {before} with one before the camera");
    assert!(behind <= without + 1);
    assert!(
        before > without + 1,
        "a lake in the picture draws no mirror"
    );
}

// Its two targets and its copy of the picture are made with the first water in the picture.
#[test]
fn req_rnd_163_a_wide_lake_with_a_bed_behind_the_camera_copies_no_picture() {
    let scene = TestScene::with_floor(Vec3::new(0., 2., 6.), Vec3::ZERO);
    let config = RenderConfig {
        water_reflection: WaterReflection::SkyAndProbes,
        ..Default::default()
    };
    let mut renderer = require_gpu!(scene.renderer(&config));
    let at = |z| Transform::from_xyz(0., 0.01, z).with_scale(Vec3::new(400., 1., 400.));
    let water = (LevelWater::default(), WaterDepth::default());
    let lake = (at(220.), Mesh::plane(), matte(0., 0., 0.), water.0, water.1);
    let lake = renderer.world_mut().spawn(lake);
    renderer.run(4).expect("frames");
    *(renderer.world_mut().get_mut::<Transform>(lake)).expect("the lake") = at(-180.);
    renderer.run(1).expect("a frame");
    let made = renderer.frame_counts().textures;
    println!("{made} textures are made when the lake comes into the picture");
    assert_eq!(made, 3);
}
