//! Reflection probes: smooth surfaces in a room mirror the room, not the sky (ADR-0095).
//!
//! The rooms glow: their walls send out a known light and reflect nothing, so that a mirror
//! of white metal has to show exactly what is seen of the wall itself. That is the reference.

use vibe_engine::core::Transform;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, Material, PointLight, QualityTier, ReflectionProbe, Reflections, RenderConfig,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

mod air;
mod fine;

/// Half the width of the rooms inside, and their height.
const HALF: f32 = 3.0;
const HEIGHT: f32 = 3.0;
/// Frames after which everything of a scene is on the GPU and its probe is drawn.
const SETTLED: u32 = 20;
/// The light of the walls; the sky is brighter than all of them.
const RED: Vec3 = Vec3::new(1.0, 0.05, 0.05);
const GREEN: Vec3 = Vec3::new(0.05, 1.0, 0.05);
const BLUE: Vec3 = Vec3::new(0.05, 0.05, 1.0);
const GREY: Vec3 = Vec3::new(0.3, 0.3, 0.3);
const SKY: f32 = 4.0;

/// White metal of a roughness.
fn metal(roughness: f32) -> Material {
    Material {
        base_color: Vec4::ONE,
        metallic: 1.0,
        roughness,
        ..Default::default()
    }
}

/// The camera of most tests: in the room, looking down at the floor in front of it.
const EYE: Vec3 = Vec3::new(0.0, 1.5, 2.5);
const TARGET: Vec3 = Vec3::new(0.0, 0.5, -1.0);

/// A closed room of 6 × 3 × 6 m inside, around the origin on the floor, seen from `eye`. Its
/// floor is `floor`, and its walls are the ceiling, -X, +X, -Z and +Z.
fn room(view: (Vec3, Vec3), floor: Material, walls: [Material; 5]) -> TestScene {
    let mut scene = TestScene::new(view.0, view.1);
    // Without a sun of its own, a scene gets one.
    scene.sun(sun_light().with_intensity(0.0));
    let (thick, side, wide) = (0.5, HALF + 0.25, 2.0 * HALF + 1.0);
    let middle = HEIGHT / 2.0;
    let [ceiling, left, right, back, front] = walls;
    let parts = [
        (
            Vec3::new(0.0, -0.25, 0.0),
            Vec3::new(wide, thick, wide),
            floor,
        ),
        (
            Vec3::new(0.0, HEIGHT + 0.25, 0.0),
            Vec3::new(wide, thick, wide),
            ceiling,
        ),
        (
            Vec3::new(-side, middle, 0.0),
            Vec3::new(thick, 4.0, wide),
            left,
        ),
        (
            Vec3::new(side, middle, 0.0),
            Vec3::new(thick, 4.0, wide),
            right,
        ),
        (
            Vec3::new(0.0, middle, -side),
            Vec3::new(wide, 4.0, thick),
            back,
        ),
        (
            Vec3::new(0.0, middle, side),
            Vec3::new(wide, 4.0, thick),
            front,
        ),
    ];
    for (place, size, material) in parts {
        scene.cube(place, size, material);
    }
    scene
}

/// The room with walls that glow: red at -X, green at +X, blue above, grey at -Z and +Z.
fn glowing_room(floor: Material) -> TestScene {
    glowing_room_from((EYE, TARGET), floor)
}

fn glowing_room_from(view: (Vec3, Vec3), floor: Material) -> TestScene {
    let walls = [glow(BLUE), glow(RED), glow(GREEN), glow(GREY), glow(GREY)];
    room(view, floor, walls)
}

fn glow(color: Vec3) -> Material {
    glowing(color, 1.0)
}

/// Puts a probe whose box is the inside of the room, or a box of `size` at `center`.
fn probe(scene: &mut TestScene, center: Vec3, size: Vec3) {
    let probe = ReflectionProbe::new(size.x, size.y, size.z).with_border(0.5);
    let doc = &mut scene.doc;
    doc.spawn("Probe")
        .position_vec(center)
        .component("ReflectionProbe", &probe)
        .build();
}

fn room_probe(scene: &mut TestScene) {
    let size = Vec3::new(2.0 * HALF, HEIGHT, 2.0 * HALF);
    probe(scene, Vec3::new(0.0, HEIGHT / 2.0, 0.0), size);
}

/// A renderer with a sky of the same light everywhere and no other light.
fn lit_by_sky(scene: &TestScene, config: RenderConfig) -> Option<HeadlessRenderer> {
    let mut config = config;
    config.debug.uniform_sky = Some(SKY);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer)
}

/// The light before tone mapping, in the 3 × 3 pixels around `place`.
fn light_at(scene: &TestScene, image: &image::Rgba32FImage, place: Vec3) -> Vec3 {
    let (x, y) = scene.pixel(place, WIDTH, HEIGHT_PX);
    let mut sum = Vec3::ZERO;
    for dy in 0..3 {
        for dx in 0..3 {
            let p = image.get_pixel(x + dx - 1, y + dy - 1).0;
            sum += Vec3::new(p[0], p[1], p[2]);
        }
    }
    sum / 9.0
}

const HEIGHT_PX: u32 = crate::common::HEIGHT;

/// Where a mirror on the floor shows `point`, seen from `eye`.
fn mirrored(eye: Vec3, point: Vec3) -> Vec3 {
    let below = Vec3::new(eye.x, -eye.y, eye.z);
    below + (point - below) * (eye.y / (eye.y + point.y))
}

/// Renders `frames` frames and the frame after them, before tone mapping, and keeps it in
/// `target/render-tests/` as `name`, scaled so that 1 is white.
fn shoot(renderer: &mut HeadlessRenderer, frames: u32, name: &str) -> image::Rgba32FImage {
    renderer.run(frames).expect("frames should render");
    let image = renderer.render_hdr(1).expect("a frame should render");
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
    std::fs::create_dir_all(&dir).expect("create image directory");
    let shown = image::RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let p = image.get_pixel(x, y).0;
        image::Rgb([0, 1, 2].map(|c| (p[c].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8))
    });
    shown
        .save(dir.join(format!("probe_{name}.png")))
        .expect("save image");
    image
}

/// Whether two colours are within `part` of each other in each channel, of the larger.
fn near(found: Vec3, expected: Vec3, part: f32) -> bool {
    (found - expected).abs().max_element() <= part * expected.max_element()
}

// REQ-RND-060, criterion 1
#[test]
fn req_rnd_060_a_mirror_floor_shows_the_walls_and_not_the_sky() {
    let mut scene = glowing_room(metal(0.05));
    let mut without = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    let before = shoot(&mut without, SETTLED, "mirror_without");
    room_probe(&mut scene);
    let mut with = lit_by_sky(&scene, RenderConfig::default()).expect("there is a GPU");
    let after = shoot(&mut with, SETTLED, "mirror_with");
    let eye = scene.eye;
    let walls = [
        (Vec3::new(-HALF, 1.5, -2.5), "red"),
        (Vec3::new(HALF, 1.5, -2.5), "green"),
        (Vec3::new(0.0, 2.0, -HALF), "grey"),
    ];
    for (wall, name) in walls {
        let seen = light_at(&scene, &after, wall);
        let floor = mirrored(eye, wall);
        let shown = light_at(&scene, &after, floor);
        let sky = light_at(&scene, &before, floor);
        assert!(
            near(shown, seen, 0.1),
            "the {name} wall {seen} is mirrored as {shown}"
        );
        assert!(
            sky.min_element() > 2.0 * seen.max_element(),
            "without probe {sky}"
        );
    }
}

// REQ-RND-060, criterion 2
#[test]
fn req_rnd_060_a_metal_ball_shows_each_wall_on_its_side() {
    let target = Vec3::new(0.0, 0.8, 0.0);
    let mut scene = glowing_room_from((EYE, target), matte(0.5, 0.5, 0.5));
    scene.sphere(Vec3::new(0.0, 0.8, 0.0), 1.0, metal(0.05));
    room_probe(&mut scene);
    let mut renderer = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    let image = shoot(&mut renderer, SETTLED, "ball");
    // Turned up, so that they mirror the walls and not the floor.
    let side = |x: f32| target + 0.5 * Vec3::new(x, 0.45, 0.4).normalize();
    let left = light_at(&scene, &image, side(-0.8));
    let right = light_at(&scene, &image, side(0.8));
    assert!(left.x > 3.0 * left.y, "the left side shows {left}");
    assert!(right.y > 3.0 * right.x, "the right side shows {right}");
    // The sky is four times as bright as the brightest wall.
    let brightest = SKY / 2.0;
    let ball = scene.pixel(Vec3::new(0.0, 0.8, 0.5), WIDTH, HEIGHT_PX);
    for dy in 0..20 {
        for dx in 0..20 {
            let p = image.get_pixel(ball.0 + dx - 10, ball.1 + dy - 10).0;
            let light = Vec3::new(p[0], p[1], p[2]).max_element();
            assert!(light < brightest, "{light} on the ball");
        }
    }
}

/// The middle of the pixels that are brighter than `limit` in all channels, within `radius`
/// pixels of `around`.
fn bright_middle(
    image: &image::Rgba32FImage,
    around: (u32, u32),
    radius: i32,
    limit: f32,
) -> Option<(f32, f32)> {
    let (mut sum, mut count) = ((0.0, 0.0), 0.0);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let (x, y) = (around.0 as i32 + dx, around.1 as i32 + dy);
            let p = image.get_pixel(x as u32, y as u32).0;
            if p[0].min(p[1]).min(p[2]) > limit {
                sum = (sum.0 + x as f32, sum.1 + y as f32);
                count += 1.0;
            }
        }
    }
    (count > 0.0).then(|| (sum.0 / count + 0.5, sum.1 / count + 0.5))
}

// REQ-RND-060, criterion 3
#[test]
fn req_rnd_060_a_mark_is_mirrored_where_it_is_calculated_to_be() {
    let mark = Vec3::new(1.0, 1.2, -HALF);
    let eyes = [EYE, Vec3::new(-1.5, 2.2, 2.0)];
    for (index, eye) in eyes.into_iter().enumerate() {
        let mut scene = glowing_room_from((eye, Vec3::new(0.5, 0.0, -1.0)), metal(0.05));
        scene.cube(mark, Vec3::new(0.5, 0.5, 0.05), glowing(Vec3::ONE, 3.0));
        room_probe(&mut scene);
        let mut renderer = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
        let image = shoot(&mut renderer, SETTLED, "mark");
        let expected = scene.pixel(mirrored(eye, mark), WIDTH, HEIGHT_PX);
        let found = bright_middle(&image, expected, 12, 1.5)
            .unwrap_or_else(|| panic!("no mark near {expected:?} from {eye}"));
        let off = ((found.0 - expected.0 as f32 - 0.5).powi(2)
            + (found.1 - expected.1 as f32 - 0.5).powi(2))
        .sqrt();
        assert!(
            off <= 3.0,
            "from place {index}, the mark is {off} pixels away from {expected:?}: {found:?}"
        );
    }
}

// REQ-RND-060, criterion 4
#[test]
fn req_rnd_060_screen_reflections_keep_the_colour_of_the_wall() {
    let mut scene = glowing_room_from((EYE, Vec3::new(-1.5, 0.5, -1.0)), metal(0.2));
    room_probe(&mut scene);
    let wall = Vec3::new(-HALF, 1.2, -1.5);
    let config = RenderConfig {
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        ..Default::default()
    };
    let mut renderer = require_gpu!(lit_by_sky(&scene, config));
    let image = shoot(&mut renderer, SETTLED, "ssr");
    let seen = light_at(&scene, &image, wall);
    let shown = light_at(&scene, &image, mirrored(scene.eye, wall));
    assert!(
        near(shown, seen, 0.1),
        "the red wall {seen} is mirrored as {shown}"
    );
}

// REQ-RND-060, criterion 5
#[test]
fn req_rnd_060_outside_the_box_nothing_changes() {
    let mut scene = glowing_room(metal(0.05));
    let mut without = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    let before = shoot(&mut without, SETTLED, "outside_without");
    probe(&mut scene, Vec3::new(40.0, 1.0, 0.0), Vec3::splat(4.0));
    let mut with = lit_by_sky(&scene, RenderConfig::default()).expect("there is a GPU");
    let after = shoot(&mut with, SETTLED, "outside_with");
    assert_eq!(
        before.as_raw(),
        after.as_raw(),
        "a probe far away changed the picture"
    );
}

// REQ-RND-061, criterion 1
#[test]
fn req_rnd_061_a_new_probe_is_read_within_seven_frames() {
    let mut scene = glowing_room(metal(0.05));
    room_probe(&mut scene);
    let mut renderer = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    let image = shoot(&mut renderer, 6, "seven_frames");
    let wall = Vec3::new(-HALF, 1.5, -1.0);
    let seen = light_at(&scene, &image, wall);
    let shown = light_at(&scene, &image, mirrored(scene.eye, wall));
    assert!(
        near(shown, seen, 0.1),
        "after 7 frames, {shown} for the wall {seen}"
    );
}

/// A room of grey walls lit by a lamp under its ceiling, with a mirror floor and a probe.
fn lamp_room() -> (TestScene, HeadlessRenderer) {
    let wall = matte(0.7, 0.7, 0.7);
    let mut scene = room(
        (EYE, TARGET),
        metal(0.05),
        std::array::from_fn(|_| wall.clone()),
    );
    room_probe(&mut scene);
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer(&config).expect("checked by the caller");
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let place = Transform {
        position: Vec3::new(0.0, 2.5, 0.0),
        ..Default::default()
    };
    renderer
        .world_mut()
        .spawn((place, PointLight::new(Vec3::ONE, 20.0).with_intensity(20.0)));
    (scene, renderer)
}

// REQ-RND-061, criterion 2
#[test]
fn req_rnd_061_a_lamp_that_goes_out_takes_its_reflection_with_it() {
    let _gpu =
        require_gpu!(TestScene::new(Vec3::ONE, Vec3::ZERO).renderer(&RenderConfig::default()));
    let (scene, mut renderer) = lamp_room();
    let wall = mirrored(scene.eye, Vec3::new(-HALF, 1.5, -1.0));
    let lit = light_at(&scene, &shoot(&mut renderer, SETTLED, "lamp_lit"), wall);
    let world = renderer.world_mut();
    let mut lamps = world.query::<&mut PointLight>();
    for mut lamp in lamps.iter_mut(world) {
        lamp.intensity = 0.0;
    }
    let soon = light_at(&scene, &shoot(&mut renderer, 6, "lamp_soon"), wall);
    let dark = light_at(&scene, &shoot(&mut renderer, SETTLED, "lamp_dark"), wall);
    assert!(lit.x > 10.0 * dark.x.max(1e-3), "lit {lit}, dark {dark}");
    let left = (soon.x - dark.x) / (lit.x - dark.x);
    assert!(
        left < 0.1,
        "{left} of the reflection is left after 7 frames"
    );
}

// REQ-RND-061, criterion 3
#[test]
fn req_rnd_061_a_still_scene_draws_no_side() {
    let mut scene = glowing_room(metal(0.05));
    room_probe(&mut scene);
    let mut renderer = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    renderer.run(SETTLED).expect("frames should render");
    let rest = renderer.frame_counts().draw_calls;
    for frame in 0..30 {
        renderer.run(1).expect("a frame should render");
        let draws = renderer.frame_counts().draw_calls;
        assert_eq!(
            draws, rest,
            "frame {frame} draws {draws} in place of {rest}"
        );
    }
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ONE,
        intensity: 0.1,
    });
    renderer.run(2).expect("frames should render");
    assert!(
        renderer.frame_counts().draw_calls > rest,
        "a change draws a side"
    );
}

/// Two rooms of 4 × 3 × 4 m inside, side by side along X, with a door between them and a
/// probe in each. The floor is `floor`; the walls glow red at -X, green at +X, blue above and
/// grey elsewhere.
fn two_rooms(view: (Vec3, Vec3), floor: Material) -> TestScene {
    let mut scene = TestScene::new(view.0, view.1);
    scene.sun(sun_light().with_intensity(0.0));
    let (wide, middle) = (8.5, HEIGHT / 2.0);
    let around = [
        (Vec3::new(0.0, -0.25, 0.0), Vec3::new(wide, 0.5, 4.5), floor),
        (
            Vec3::new(0.0, HEIGHT + 0.25, 0.0),
            Vec3::new(wide, 0.5, 4.5),
            glow(BLUE),
        ),
        (
            Vec3::new(-4.25, middle, 0.0),
            Vec3::new(0.5, 4.0, 4.5),
            glow(RED),
        ),
        (
            Vec3::new(4.25, middle, 0.0),
            Vec3::new(0.5, 4.0, 4.5),
            glow(GREEN),
        ),
        (
            Vec3::new(0.0, middle, -2.25),
            Vec3::new(wide, 4.0, 0.5),
            glow(GREY),
        ),
        (
            Vec3::new(0.0, middle, 2.25),
            Vec3::new(wide, 4.0, 0.5),
            glow(GREY),
        ),
    ];
    // The wall between them, around a door of 1.2 × 2.2 m.
    let between = [
        (Vec3::new(0.0, middle, -1.3), Vec3::new(0.2, HEIGHT, 1.4)),
        (Vec3::new(0.0, middle, 1.3), Vec3::new(0.2, HEIGHT, 1.4)),
        (Vec3::new(0.0, 2.6, 0.0), Vec3::new(0.2, 0.8, 1.2)),
    ];
    let between = between.map(|(place, size)| (place, size, glow(GREY)));
    for (place, size, material) in around.into_iter().chain(between) {
        scene.cube(place, size, material);
    }
    let size = Vec3::new(3.9, HEIGHT, 4.0);
    probe(&mut scene, Vec3::new(-2.05, middle, 0.0), size);
    probe(&mut scene, Vec3::new(2.05, middle, 0.0), size);
    scene
}

// REQ-RND-061, criterion 4
#[test]
fn req_rnd_061_walking_between_boxes_shows_no_jump() {
    let view = (Vec3::new(-2.5, 1.2, 0.0), Vec3::new(1.5, 0.0, 0.0));
    let scene = two_rooms(view, metal(0.35));
    let mut renderer = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    let image = shoot(&mut renderer, 3 * SETTLED, "between_boxes");
    let steps: Vec<f32> = (0..=20)
        .map(|step| {
            let x = -1.0 + 0.1 * step as f32;
            luma(light_at(&scene, &image, Vec3::new(x, 0.0, 0.0)))
        })
        .collect();
    // Without a border, the gap between the boxes shows the sky: a step of 60 %.
    for pair in steps.windows(2) {
        let change = (pair[1] - pair[0]).abs() / pair[0].max(pair[1]);
        assert!(change <= 0.25, "a jump of {change}: {steps:?}");
    }
}

// REQ-RND-062, criterion 1
#[test]
fn req_rnd_062_a_scene_without_a_probe_has_no_probe_pass() {
    let scene = glowing_room(metal(0.05));
    let mut renderer = require_gpu!(lit_by_sky(&scene, RenderConfig::default()));
    renderer.run(2).expect("frames should render");
    let passes = renderer.measure_passes().expect("a frame should render");
    let names: Vec<&str> = passes.iter().map(|pass| pass.name.as_str()).collect();
    assert!(!names.contains(&"reflection_probes"), "{names:?}");
    let mut probed = glowing_room(metal(0.05));
    room_probe(&mut probed);
    let mut renderer = lit_by_sky(&probed, RenderConfig::default()).expect("there is a GPU");
    renderer.run(2).expect("frames should render");
    let passes = renderer.measure_passes().expect("a frame should render");
    assert!(passes.iter().any(|pass| pass.name == "reflection_probes"));
}
