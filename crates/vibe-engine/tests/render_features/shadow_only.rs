//! REQ-RND-157, criterion 6. What only casts a shadow is in no view that shows the scene.
//!
//! One test for each kind of view. Each has a scene with one thing that is the only red in
//! it, and takes three pictures: without the thing, with the thing as it only casts, and with
//! the thing as every other. The third shows that the test looks at that view: the thing
//! leaves a trace there. The second has to be free of that trace, while the shadow of the
//! thing lies on the floor.

use std::ops::Range;

use serde_json::json;
use vibe_engine::core::ecs::Entity;
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    BandEdge, Bloom, BloomSettings, ClearCoat, DebugVisualization, DirectionalLight, LevelWater,
    Material, Mesh, MeshShadow, MeshSource, PrimitiveType, ReflectionProbe, RenderConfig,
    Smoothing, Surface, SurfaceLook, SurfaceLooks,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

mod other_views;

/// From where the camera of most scenes looks at the middle of the floor.
const EYE: Vec3 = Vec3::new(0.0, 6.0, 10.0);

/// A scene, how it is drawn, and the thing in it.
struct View<'a> {
    name: &'a str,
    scene: TestScene,
    renderer: &'a dyn Fn(&TestScene) -> Option<HeadlessRenderer>,
    /// The thing: a cube at a place, of a size, of a material.
    thing: (Vec3, Vec3, Material),
    /// How far the thing moves in each frame.
    step: Vec3,
    /// Frames before the picture.
    frames: u32,
}

impl View<'_> {
    /// The picture of the scene with the thing as `shadow` says, or without it.
    fn shoot(&self, shadow: Option<MeshShadow>) -> Option<Shot> {
        let mut renderer = (self.renderer)(&self.scene)?;
        let (position, scale, material) = self.thing.clone();
        let place = Transform {
            position,
            scale,
            ..Transform::default()
        };
        let thing = shadow.map(|shadow| {
            let mesh = Mesh {
                shadow,
                ..Mesh::cube()
            };
            renderer.world_mut().spawn((place, mesh, material))
        });
        for _ in 0..self.frames {
            if let Some(thing) = thing.filter(|_| self.step != Vec3::ZERO) {
                let place = renderer.world_mut().get_mut::<Transform>(thing);
                place.expect("the thing").position += self.step;
            }
            renderer.run(1).expect("a frame");
        }
        let name = shadow.map_or("without".into(), |shadow| format!("{shadow:?}"));
        let name = format!("shadow_only_{}_{name}", self.name);
        Some(self.scene.shoot_with(&mut renderer, &name, 1))
    }

    /// Checks the view. `trace` says how much of the thing a picture has, given the picture
    /// without the thing, and `least` is how much the test needs to see of a thing that is
    /// seen. `floor` is a point in the shadow of the thing, if the view shows the floor.
    fn check(&self, trace: impl Fn(&Shot, &Shot) -> f32, least: f32, floor: Option<Vec3>) {
        let without = require_gpu!(self.shoot(None));
        let only = self.shoot(Some(MeshShadow::Only)).expect("a GPU");
        let casts = self.shoot(Some(MeshShadow::Casts)).expect("a GPU");
        let (seen, unseen) = (trace(&casts, &without), trace(&only, &without));
        let what = format!(
            "{}: {seen} of it seen, {unseen} as it only casts",
            self.name
        );
        assert!(seen > least, "{what}");
        assert!(unseen.abs() <= 0.01 * seen, "{what}");
        if let Some(floor) = floor {
            let (lit, shaded) = (without.luma(floor), only.luma(floor));
            assert!(
                shaded < 0.8 * lit,
                "{what}; the floor {lit}, in its shadow {shaded}"
            );
        }
    }
}

/// How much redder than green and blue the pixels of an area are, in pixels of pure red.
fn red_in(shot: &Shot, columns: Range<u32>, rows: Range<u32>) -> f32 {
    let pixels = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
    let red = pixels.map(|(x, y)| {
        let [r, g, b, _] = shot.image.get_pixel(x, y).0;
        f32::from(r.saturating_sub(g.max(b))) / 255.0
    });
    red.sum()
}

/// The red of a whole picture that the picture `without` the thing does not have.
fn red(shot: &Shot, without: &Shot) -> f32 {
    let all = |shot| red_in(shot, 0..WIDTH, 0..HEIGHT);
    all(shot) - all(without)
}

/// How much two pictures differ in the rows, in pixels that are black in one and white in
/// the other.
fn differs_in(rows: Range<u32>) -> impl Fn(&Shot, &Shot) -> f32 {
    move |shot, without| {
        let pixels = rows.clone().flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
        let differences = pixels.map(|(x, y)| {
            let (a, b) = (
                shot.image.get_pixel(x, y).0,
                without.image.get_pixel(x, y).0,
            );
            f32::from(a[1].abs_diff(b[1])) / 255.0
        });
        differences.sum()
    }
}

fn red_matte() -> Material {
    matte(0.9, 0.02, 0.02)
}

fn red_light(times: f32) -> Material {
    glowing(Vec3::new(1.0, 0.02, 0.02), times)
}

/// A floor under a sun that shines `towards`, and casts shadows.
fn floor_under_a_sun(eye: Vec3, towards: Vec3, intensity: f32) -> TestScene {
    let mut scene = TestScene::with_floor(eye, Vec3::ZERO);
    let sun = DirectionalLight::new(towards.normalize(), Vec3::ONE);
    scene.sun(sun.with_intensity(intensity).with_shadows(true));
    scene
}

/// The point of the floor in the middle of the shadow of a thing at `place`, under a sun that
/// shines `towards`.
fn shadow_of(towards: Vec3, place: Vec3) -> Vec3 {
    place - towards * (place.y / towards.y)
}

fn with_shadows(
    change: impl Fn(&mut RenderConfig),
) -> impl Fn(&TestScene) -> Option<HeadlessRenderer> {
    move |scene| {
        let mut config = RenderConfig::default();
        cast_shadows(&mut config);
        change(&mut config);
        scene.renderer(&config)
    }
}

/// A red cube above the floor, in the picture.
fn cube_in_the_picture<'a>(
    name: &'a str,
    renderer: &'a dyn Fn(&TestScene) -> Option<HeadlessRenderer>,
) -> View<'a> {
    View {
        name,
        scene: floor_under_a_sun(EYE, sun_light().direction, 2.0),
        renderer,
        thing: (Vec3::new(1.0, 2.0, 0.0), Vec3::ONE, red_matte()),
        step: Vec3::ZERO,
        frames: 2,
    }
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_is_not_in_the_picture_of_the_camera() {
    // Both ways to light a surface.
    let ways = [
        ("camera", Surface::Deferred),
        ("camera_forward", Surface::Forward),
    ];
    for (name, surface) in ways {
        let renderer = with_shadows(|config| config.surface = surface);
        let view = cube_in_the_picture(name, &renderer);
        let place = view.thing.0;
        view.check(red, 50.0, Some(shadow_of(sun_light().direction, place)));
        // Behind it the floor is as without it: it is not in the depth of the camera either.
        let without = require_gpu!(view.shoot(None));
        let only = view.shoot(Some(MeshShadow::Only)).expect("a GPU");
        let (behind, floor) = (only.color(place), without.color(place));
        let apart = (behind - floor).abs().max_element();
        assert!(apart < 0.02, "{name}: {behind} for {floor}");
    }
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_is_not_in_the_depth_of_the_camera() {
    let renderer = with_shadows(|config| config.debug.mode = Some(DebugVisualization::Depth));
    let view = cube_in_the_picture("depth", &renderer);
    // The view of depths shows no shadows.
    view.check(differs_in(0..HEIGHT), 10.0, None);
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_does_not_glow_into_the_picture() {
    let renderer = with_shadows(|config| {
        config.debug.uniform_sky = Some(0.0);
        config.bloom = Bloom::Glow(BloomSettings::default());
    });
    // The cube is just past the right edge of the picture, and its shadow is in it.
    let place = Vec3::new(11.9, 2.0, 0.0);
    let towards = Vec3::new(-1.0, -1.0, 0.0);
    let view = View {
        name: "glow",
        scene: floor_under_a_sun(EYE, towards, 2.0),
        renderer: &renderer,
        thing: (place, Vec3::ONE, red_light(400.0)),
        step: Vec3::ZERO,
        frames: 2,
    };
    let without = require_gpu!(view.shoot(None));
    for corner in [-0.5, 0.5] {
        let corner = place + Vec3::new(-0.5, corner, corner);
        assert!(without.pixel_inside(corner).is_none(), "{corner}");
    }
    view.check(red, 5.0, Some(shadow_of(towards, place)));
}

/// Dark bars that stand behind the middle of the floor, so that the picture has many edges.
fn bars(scene: &mut TestScene) {
    for bar in -15..=15 {
        let place = Vec3::new(0.4 * bar as f32, 2.0, -6.0);
        scene.cube(place, Vec3::new(0.15, 4.0, 0.15), matte(0.02, 0.02, 0.02));
    }
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_moves_nothing_in_the_picture() {
    let renderer = with_shadows(|config| config.smoothing = Smoothing::Temporal);
    let mut scene = floor_under_a_sun(EYE, sun_light().direction, 2.0);
    bars(&mut scene);
    // The cube passes before the bars, and its shadow lies on the floor below them.
    let (start, step, frames) = (Vec3::new(-2.0, 4.0, 2.0), Vec3::new(0.1, 0.0, 0.0), 24);
    let end = start + step * frames as f32;
    let middle = scene.pixel(end, WIDTH, HEIGHT).1;
    let view = View {
        name: "motion",
        scene,
        renderer: &renderer,
        thing: (start, Vec3::ONE, red_matte()),
        step,
        frames,
    };
    let floor = shadow_of(sun_light().direction, end);
    assert!(view.scene.pixel(floor, WIDTH, HEIGHT).1 > middle + 40);
    // Where the cube moves, the smoothing over time would take the picture of the frame
    // before from another place.
    view.check(differs_in(middle - 30..middle + 30), 50.0, Some(floor));
}

/// Where the cube of the tests of probes is: behind the camera, where a ball of metal in the
/// picture mirrors it.
const BEHIND_THE_CAMERA: Vec3 = Vec3::new(0.0, 5.0, 14.0);

/// A ball of metal in a reflection probe, under a sun that shines from behind the camera, so
/// that the shadow of a cube behind the camera falls before it. Gives the way of the sun.
fn mirror_ball_in_a_probe() -> (TestScene, Vec3) {
    let towards = Vec3::new(0.0, -1.0, -1.6);
    let mut scene = floor_under_a_sun(EYE, towards, 2.0);
    scene.sphere(Vec3::new(0.0, 1.0, 0.0), 2.0, mirror(Vec3::ONE));
    let probe = ReflectionProbe::new(12.0, 6.0, 12.0).with_border(0.5);
    let entity = scene
        .doc
        .spawn("Probe")
        .position_vec(Vec3::new(0.0, 3.0, 0.0));
    entity.component("ReflectionProbe", &probe).build();
    (scene, towards)
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_is_not_in_a_reflection_probe() {
    let renderer = with_shadows(|_| {});
    let (scene, towards) = mirror_ball_in_a_probe();
    let place = BEHIND_THE_CAMERA;
    let view = View {
        name: "probe",
        scene,
        renderer: &renderer,
        thing: (place, Vec3::splat(2.0), red_light(3.0)),
        step: Vec3::ZERO,
        frames: 24,
    };
    view.check(red, 5.0, Some(shadow_of(towards, place)));
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_is_not_mirrored_in_water() {
    let renderer = with_shadows(|_| {});
    // Water with an island. The cube glows above the water, over the upper edge of the
    // picture, and its shadow falls on the island.
    let mut scene = TestScene::new(Vec3::new(0.0, 6.0, 6.0), Vec3::new(0.0, 0.0, 1.0));
    let mut black = matte(0.001, 0.002, 0.003);
    black.roughness = 0.08;
    let water = scene
        .doc
        .spawn_plane()
        .scale(32.0, 1.0, 32.0)
        .material(black);
    water
        .component("LevelWater", &LevelWater { ripples: 0.0 })
        .build();
    scene.exposed(0.0);
    let towards = Vec3::new(0.6, -1.0, 0.8);
    let sun = DirectionalLight::new(towards.normalize(), Vec3::ONE);
    scene.sun(sun.with_intensity(1.0).with_shadows(true));
    let place = Vec3::new(0.0, 5.0, -4.0);
    let island = shadow_of(towards, place);
    scene.cube(island, Vec3::new(2.5, 0.08, 2.5), matte(0.5, 0.5, 0.5));
    let view = View {
        name: "water",
        scene,
        renderer: &renderer,
        thing: (place, Vec3::ONE, red_light(24.0)),
        step: Vec3::ZERO,
        frames: 3,
    };
    let without = require_gpu!(view.shoot(None));
    assert!(without.pixel_inside(place).is_none());
    view.check(red, 20.0, Some(island + Vec3::Y * 0.04));
}

// REQ-RND-157, criterion 6
#[test]
fn req_rnd_157_what_only_casts_bounces_no_light() {
    // The sun shines on a red wall, as in `indirect_light`. The floor before the wall gets
    // its red light, and the floor behind it is in its shadow.
    let renderer = |scene: &TestScene| crate::indirect_light::renderer(scene, true, 0.0);
    let scene = floor_under_a_sun(Vec3::new(0.0, 3.0, 8.0), Vec3::new(-1.0, -0.5, 0.0), 3.0);
    let before = scene.pixel(Vec3::new(-1.5, 0.0, 0.0), WIDTH, HEIGHT);
    let view = View {
        name: "bounced",
        scene,
        renderer: &renderer,
        thing: (
            Vec3::new(-2.5, 1.5, 0.0),
            Vec3::new(1.0, 3.0, 4.0),
            red_matte(),
        ),
        step: Vec3::ZERO,
        frames: crate::indirect_light::SETTLED,
    };
    let patch = |shot: &Shot| red_in(shot, before.0 - 8..before.0 + 8, before.1 - 4..before.1 + 4);
    let bounced = |shot: &Shot, without: &Shot| patch(shot) - patch(without);
    view.check(bounced, 1.0, Some(Vec3::new(-5.0, 0.0, 0.0)));
}

// REQ-RND-157, criterion 7
#[test]
fn req_rnd_157_an_editor_shows_what_only_casts_in_one_colour() {
    let renderer = with_shadows(|config| config.debug.shadow_only_shown = true);
    let view = cube_in_the_picture("editor", &renderer);
    let place = view.thing.0;
    let without = require_gpu!(view.shoot(None));
    let only = view.shoot(Some(MeshShadow::Only)).expect("a GPU");
    // The cube is red, and it is shown in blue.
    let (floor, shown) = (without.color(place), only.color(place));
    assert!(
        (floor.z - floor.x).abs() < 0.02,
        "the floor is grey: {floor}"
    );
    assert!(shown.z > shown.x + 0.2, "{shown}");
    assert_eq!(red(&only, &without), 0.0);
    // What is seen keeps its colour.
    let casts = view.shoot(Some(MeshShadow::Casts)).expect("a GPU");
    let seen = casts.color(place);
    assert!(seen.x > seen.z + 0.2, "{seen}");
}
