//! What the mirrored view of level water draws (issue #1728, REQ-RND-093).

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::{Camera, Entity, Mesh, With};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{LevelWater, Material, RenderConfig, WaterReflection};
use vibe_engine::scene::SceneBuilderExt;

/// The draws that water has without a mirrored view: the box that the depth is asked about, and
/// the water itself.
const OWN: u64 = 2;

/// The frames until the answer about the depth is there.
const LATE: u32 = 4;

/// A smooth black sheet, as water with gentle ripples or as ground.
fn sheet(scene: &mut TestScene, is_water: bool, size: f32, z: f32) {
    let sheet = scene.doc.spawn_plane().scale(size, 1., size);
    let sheet = sheet.position(0., 0., z).material(Material {
        roughness: 0.1,
        ..matte(0., 0., 0.)
    });
    if is_water {
        sheet.component("LevelWater", &LevelWater::default())
    } else {
        sheet
    }
    .build();
}

/// How many draws a small pond far off adds, with a block over it or beside it.
fn draws_of_the_pond(x: f32) -> Option<u64> {
    let draws = |is_water: bool| {
        let mut scene = TestScene::new(Vec3::new(0., 3., 10.), Vec3::new(0., 1., -20.));
        sheet(&mut scene, is_water, 8., -30.);
        scene.cube(Vec3::new(x, 1., -38.), Vec3::ONE, matte(0.8, 0.5, 0.5));
        let mut renderer = scene.renderer(&RenderConfig::default())?;
        renderer.run(2).expect("frames");
        Some(renderer.frame_counts().draw_calls)
    };
    Some(draws(true)? - draws(false)?)
}

#[test]
fn req_rnd_093_a_far_pond_draws_no_block_that_it_cannot_show() {
    let over = require_gpu!(draws_of_the_pond(0.));
    let beside = draws_of_the_pond(12.).expect("same GPU");
    println!("the pond adds {over} draws with a block behind it, {beside} with one beside it");
    assert_eq!(
        over,
        beside + 1,
        "a block beside the pond is drawn into its mirror"
    );
}

/// A pond with a block behind it, and a wall before the camera, or high over everything.
fn pond_behind_a_wall(is_water: bool, is_hidden: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 2., 6.), Vec3::new(0., 1., 0.));
    sheet(&mut scene, is_water, 4., -4.);
    scene.cube(Vec3::new(0., 1., -7.), Vec3::ONE, matte(0.8, 0.3, 0.2));
    let place = if is_hidden { AT_THE_CAMERA } else { AWAY };
    scene.cube(place, WALL, matte(0.5, 0.5, 0.5));
    scene.sun(sun_light());
    scene
}

const WALL: Vec3 = Vec3::new(20., 20., 0.2);
const AT_THE_CAMERA: Vec3 = Vec3::new(0., 0., 2.);
const AWAY: Vec3 = Vec3::new(0., 0., 40.);

fn draws_after(renderer: &mut HeadlessRenderer, frames: u32) -> u64 {
    renderer.run(frames).expect("frames");
    renderer.frame_counts().draw_calls
}

#[test]
fn req_rnd_093_water_behind_a_wall_draws_no_mirrored_view() {
    let draws = |is_water: bool, is_hidden: bool| {
        let scene = pond_behind_a_wall(is_water, is_hidden);
        let mut renderer = scene.renderer(&RenderConfig::default())?;
        Some(draws_after(&mut renderer, 2 * LATE))
    };
    let open = require_gpu!(draws(true, false)) - draws(false, false).expect("same GPU");
    let hidden = draws(true, true).expect("same GPU") - draws(false, true).expect("same GPU");
    println!("the water adds {open} draws in the open and {hidden} behind the wall");
    assert!(open > OWN, "the water draws no mirrored view");
    assert!(hidden <= OWN, "{hidden} draws for water that nobody sees");
}

/// The wall, which is larger than everything else.
fn wall(renderer: &mut HeadlessRenderer) -> Entity {
    let world = renderer.world_mut();
    let mut meshes = world.query_filtered::<(Entity, &Transform), With<Mesh>>();
    let wall = meshes.iter(world).find(|(_, place)| place.scale == WALL);
    wall.expect("a wall").0
}

// The answer about the depth is late. Until it is there, the water mirrors the sky.
#[test]
fn req_rnd_093_the_mirror_is_back_four_frames_after_the_wall_is_gone() {
    let config = RenderConfig::default();
    let mut open = require_gpu!(pond_behind_a_wall(true, false).renderer(&config));
    let in_the_open = draws_after(&mut open, 2 * LATE);
    let mut renderer = pond_behind_a_wall(true, true)
        .renderer(&config)
        .expect("same GPU");
    let hidden = draws_after(&mut renderer, 2 * LATE);
    move_wall(&mut renderer, AWAY);
    let first = draws_after(&mut renderer, 1);
    let later = draws_after(&mut renderer, LATE);
    println!("{hidden} draws behind the wall, then {first}, then {later}; {in_the_open} without");
    assert!(
        first < in_the_open,
        "the answer is there in the same frame?"
    );
    assert_eq!(later, in_the_open, "the water has no mirror yet");
    let [now, always] = [&mut renderer, &mut open].map(|r| r.render_hdr(1).expect("a picture"));
    assert_eq!(now.as_raw(), always.as_raw(), "the wall left something");
}

// Whoever jumps past the wall must not see the answer about the place before.
#[test]
fn req_rnd_093_a_camera_that_jumps_past_the_wall_has_the_mirror_at_once() {
    let config = RenderConfig::default();
    let mut renderer = require_gpu!(pond_behind_a_wall(true, true).renderer(&config));
    let hidden = draws_after(&mut renderer, 2 * LATE);
    let rotation = vibe_engine::math::Quat::IDENTITY;
    renderer.move_camera(Vec3::new(0., 2., 1.), rotation);
    let first = draws_after(&mut renderer, 1);
    let later = draws_after(&mut renderer, 2 * LATE);
    println!("{hidden} draws behind the wall, {first} after the jump, {later} at rest");
    assert_eq!(first, later, "the first picture has no mirror");
    assert!(first >= hidden, "nothing is drawn into it");
}

/// The light of the next frame at two places of the pond that mirror the block.
fn light_on_the_pond(scene: &TestScene, renderer: &mut HeadlessRenderer) -> [Vec3; 2] {
    let picture = renderer.render_hdr(1).expect("a picture");
    [Vec3::new(0., 0., -2.8), Vec3::new(0.2, 0., -3.4)].map(|place| {
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
        assert!(light.is_finite());
        light
    })
}

// The picture of the mirror is an old one then, or was never drawn.
#[test]
fn req_rnd_093_until_the_answer_is_there_the_water_mirrors_the_sky() {
    let config = RenderConfig::default();
    let scene = pond_behind_a_wall(true, false);
    let mut open = require_gpu!(scene.renderer(&config));
    let block = light_on_the_pond(&scene, &mut open);
    let of_the_sky = RenderConfig {
        water_reflection: WaterReflection::SkyAndProbes,
        ..config.clone()
    };
    let mut open = scene.renderer(&of_the_sky).expect("same GPU");
    let sky = light_on_the_pond(&scene, &mut open);
    let behind = pond_behind_a_wall(true, true);
    let mut renderer = behind.renderer(&config).expect("same GPU");
    draws_after(&mut renderer, 2 * LATE);
    move_wall(&mut renderer, AWAY);
    let first = light_on_the_pond(&scene, &mut renderer);
    println!("{first:?} at first, {sky:?} of the sky, {block:?} with the block");
    for i in 0..2 {
        assert!(first[i].abs_diff_eq(sky[i], 0.002), "not the sky");
        assert!(
            !first[i].abs_diff_eq(block[i], 0.01),
            "no block in the mirror"
        );
    }
}

/// How many draws the water adds with a box of a size far behind it.
fn draws_with_a_far_box(size: f32, glow: f32, water_reflection: WaterReflection) -> Option<u64> {
    let config = RenderConfig {
        water_reflection,
        ..RenderConfig::default()
    };
    let draws = |is_water: bool| {
        let mut scene = TestScene::new(Vec3::new(0., 3., 10.), Vec3::new(0., 1., -20.));
        sheet(&mut scene, is_water, 60., 0.);
        let look = Material {
            emissive: Vec3::splat(glow),
            ..matte(0.8, 0.5, 0.5)
        };
        scene.cube(Vec3::new(0., 1.5, -90.), Vec3::splat(size), look);
        let mut renderer = scene.renderer(&config)?;
        Some(draws_after(&mut renderer, 2))
    };
    Some(draws(true)? - draws(false)?)
}

// The mirrored picture has 135 rows, so at 100 m a ball of 1 m across fills 1.1 of them, and the
// ball around a box is 1.7 times as large as the box.
#[test]
fn req_rnd_093_the_mirror_leaves_out_what_is_small_in_it_unless_it_shines() {
    let (fine, coarse) = (
        WaterReflection::MirroredView,
        WaterReflection::CoarseMirroredView,
    );
    let drawn = |size, glow, mirror| draws_with_a_far_box(size, glow, mirror).expect("same GPU");
    let without = require_gpu!(draws_with_a_far_box(0.1, 0., fine));
    assert_eq!(drawn(0.8, 0., fine), without, "a box of 1.5 pixels");
    assert_eq!(drawn(1.5, 0., fine), without + 1, "a box of 2.8 pixels");
    assert_eq!(drawn(1.5, 0., coarse), without, "a box of 2.8 pixels");
    assert_eq!(drawn(3., 0., coarse), without + 1, "a box of 5.5 pixels");
    for mirror in [fine, coarse] {
        assert_eq!(drawn(0.1, 5., mirror), without + 1, "a small lamp");
    }
}

fn move_wall(renderer: &mut HeadlessRenderer, to: Vec3) {
    let wall = wall(renderer);
    let mut place = renderer.world_mut().get_mut::<Transform>(wall).expect("it");
    place.position = to;
}

// The answers from before the first cut are of the place that the second one comes back to.
#[test]
fn req_rnd_093_a_camera_that_jumps_away_and_back_has_the_mirror_at_once() {
    let config = RenderConfig::default();
    let scene = pond_behind_a_wall(true, true);
    let mut renderer = require_gpu!(scene.renderer(&config));
    let hidden = draws_after(&mut renderer, 2 * LATE);
    move_wall(&mut renderer, AWAY);
    let open = pond_behind_a_wall(true, false);
    let mut always = open.renderer(&config).expect("same GPU");
    let in_the_open = draws_after(&mut always, 2 * LATE);
    assert!(hidden < in_the_open, "nothing was hidden");
    let block = light_on_the_pond(&open, &mut always);
    let rotation = |renderer: &mut HeadlessRenderer| {
        let world = renderer.world_mut();
        let mut cameras = world.query::<(&Transform, &Camera)>();
        cameras.iter(world).next().expect("a camera").0.rotation
    };
    let home = rotation(&mut renderer);
    renderer.move_camera(Vec3::new(0., 2., 1.), home);
    draws_after(&mut renderer, 1);
    renderer.move_camera(Vec3::new(0., 2., 6.), home);
    for frame in 0..LATE {
        let light = light_on_the_pond(&open, &mut renderer);
        let draws = renderer.frame_counts().draw_calls;
        println!("frame {frame}: {draws} draws, {light:?} for {block:?}");
        assert_eq!(draws, in_the_open, "frame {frame} has no mirror");
        for (light, block) in light.iter().zip(block) {
            assert!(light.abs_diff_eq(block, 0.002), "{light} for {block}");
        }
    }
}

// The question is about a box that is larger than the water, so that the mirror is there before the
// water is. A wall that hides the water alone does not save the view.
#[test]
fn req_rnd_093_the_wall_has_to_hide_the_room_over_the_water_as_well() {
    let draws = |is_water: bool, top: f32| {
        let mut scene = pond_behind_a_wall(is_water, false);
        let place = AT_THE_CAMERA.with_y((top - 1.) / 2.);
        let wall = WALL.with_y(top + 1.);
        scene.cube(place, wall, matte(0.5, 0.5, 0.5));
        let mut renderer = scene.renderer(&RenderConfig::default())?;
        let draws = draws_after(&mut renderer, 3 * LATE);
        Some((draws, renderer.render_hdr(1).expect("a picture")))
    };
    for (top, has_view) in [(1.65, true), (4., false)] {
        let (water, picture) = require_gpu!(draws(true, top));
        let (ground, same) = draws(false, top).expect("same GPU");
        let added = water - ground;
        println!("a wall up to {top} m: the water adds {added} draws");
        assert_eq!(picture.as_raw(), same.as_raw(), "the wall hides the water");
        assert_eq!(added > OWN, has_view, "{added} draws, {top} m");
    }
}
