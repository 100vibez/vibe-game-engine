//! Light of a lamp that stands inside a body which throws no shadow of it (issue #1306).
//!
//! The rooms were also drawn by a path tracer: 64 bounces, 4096 samples, the same surfaces,
//! linear light. There the bodies at the lamp stop bounced light, but not the lamp's own.

use vibe_engine::math::Vec3;
use vibe_engine::prelude::{Entity, ExcludeFromLampShadow};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, IndirectLight, LampShadows, Material, PointLight, RenderConfig,
};
use vibe_engine::scene::{ComponentData, EntityIdMap, SceneBuilderExt};

use crate::common::*;

/// Frames after which the light of these small rooms changes by no more than a few percent.
const SETTLED: u32 = 60;

/// A box: its middle and its size.
type Block = ([f32; 3], [f32; 3]);

const ROOM: [Block; 6] = [
    ([0.0, -0.25, 0.0], [7.0, 0.5, 7.0]),
    ([0.0, 4.25, 0.0], [7.0, 0.5, 7.0]),
    ([-3.25, 2.0, 0.0], [0.5, 5.0, 7.0]),
    ([3.25, 2.0, 0.0], [0.5, 5.0, 7.0]),
    ([0.0, 2.0, -3.25], [7.0, 5.0, 0.5]),
    ([0.0, 2.0, 3.25], [7.0, 5.0, 0.5]),
];
/// Stands between the lamp and the places that are measured.
const POST: Block = ([0.3, 0.75, -0.6], [1.0, 1.5, 1.0]);
const LAMP: Vec3 = Vec3::new(1.8, 1.2, -2.4);
/// Places on the post and beside it that the lamp does not reach.
const SHADOW: [Vec3; 3] = [
    Vec3::new(0.3, 0.8, -0.1),
    Vec3::new(-0.2, 0.8, -0.6),
    Vec3::new(-0.6, 0.0, 0.1),
];

/// A closed body around the middle of the lamp.
const BALL: [Block; 1] = [([0.0; 3], [0.06; 3])];
/// Open on top.
const BOWL: [Block; 5] = [
    ([0.0, -0.1, 0.0], [0.2, 0.01, 0.2]),
    ([-0.1, -0.03, 0.0], [0.01, 0.14, 0.2]),
    ([0.1, -0.03, 0.0], [0.01, 0.14, 0.2]),
    ([0.0, -0.03, -0.1], [0.2, 0.14, 0.01]),
    ([0.0, -0.03, 0.1], [0.2, 0.14, 0.01]),
];

/// A closed grey room with a post, a lamp behind it and a body at the lamp, which is marked
/// as one that throws no shadow of the lamp, or not.
fn room(body: &[Block], marked: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(-2.7, 3.3, 2.7), Vec3::new(1.0, 0.6, -1.0));
    let grey = Material {
        roughness: 1.0,
        ..matte(0.5, 0.5, 0.5)
    };
    for (place, size) in ROOM.iter().chain([&POST]) {
        scene.cube((*place).into(), (*size).into(), grey.clone());
    }
    let light = PointLight::new(Vec3::ONE, 1000.0)
        .with_intensity(100.0)
        .with_shadows(true);
    let lamp = scene
        .doc
        .spawn("Lamp")
        .position_vec(LAMP)
        .component("PointLight", &light)
        .build();
    let first = scene.doc.entities.len();
    for (place, size) in body {
        scene.cube(LAMP + Vec3::from(*place), (*size).into(), grey.clone());
    }
    if marked {
        let mark = ComponentData(serde_json::json!({ "lamp": lamp }));
        for piece in &mut scene.doc.entities[first..] {
            piece
                .components
                .insert("ExcludeFromLampShadow".into(), mark.clone());
        }
    }
    scene
}

/// A renderer whose only light is the lamp.
fn renderer(scene: &TestScene) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    show_bounced_light_at_once(&mut renderer);
    Some(renderer)
}

/// The mean light of the places in the shadow, after a number of frames.
fn in_shadow(scene: &TestScene, renderer: &mut HeadlessRenderer) -> f32 {
    renderer.run(SETTLED).expect("frames should render");
    let image = renderer.render_hdr(1).expect("a frame should render");
    let light = |place: Vec3| {
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        image.get_pixel(x, y).0[1]
    };
    SHADOW.map(light).iter().sum::<f32>() / SHADOW.len() as f32
}

fn assert_near(found: f32, expected: f32, share: f32, what: &str) {
    println!(
        "{what}: {found}, path tracer {expected}, {}",
        found / expected
    );
    assert!(
        (found - expected).abs() < share * expected,
        "{what}: {found}, and the path tracer has {expected}"
    );
}

/// The path tracer's light at [`SHADOW`], mean of the three.
const NOTHING_AT_THE_LAMP: f32 = 0.610;
const MARKED_BOWL: f32 = 0.705;

// REQ-RND-020, REQ-RND-090
#[test]
fn req_rnd_020_a_marked_body_at_a_lamp_does_not_take_its_light_from_the_probes() {
    let empty = room(&[], true);
    let mut without = require_gpu!(renderer(&empty));
    let light = in_shadow(&empty, &mut without);
    assert_near(light, NOTHING_AT_THE_LAMP, 0.1, "nothing at the lamp");
    drop(without);

    // It is too small to stop light that bounced.
    let ball = room(&BALL, true);
    let light = in_shadow(&ball, &mut renderer(&ball).expect("there is a GPU"));
    assert_near(light, NOTHING_AT_THE_LAMP, 0.1, "a closed body");

    // The lamp lights the bowl, which sends much of it up again.
    let bowl = room(&BOWL, true);
    let light = in_shadow(&bowl, &mut renderer(&bowl).expect("there is a GPU"));
    assert_near(light, MARKED_BOWL, 0.25, "an open bowl");
}

// REQ-RND-090, criterion 2
#[test]
fn req_rnd_090_the_probes_follow_a_mark_that_is_removed_and_set_again() {
    let scene = room(&BALL, true);
    let mut renderer = require_gpu!(renderer(&scene));
    let lit = in_shadow(&scene, &mut renderer);
    let world = renderer.world_mut();
    let ids = world.resource::<EntityIdMap>();
    let of = |name: &str| {
        let found = scene.doc.entities.iter().rfind(|e| e.name == name);
        let id = found.expect("it is in the scene").id;
        ids.get_entity(id).expect("it is in the world")
    };
    let ball: Entity = of("Cube");
    let mark = *world
        .get::<ExcludeFromLampShadow>(ball)
        .expect("the body is marked");
    world.remove::<ExcludeFromLampShadow>(ball);
    // The probes go on from what they measured, so they are still on their way, as after a
    // lamp was dimmed.
    let dark = in_shadow(&scene, &mut renderer);
    assert!(
        dark < 0.75 * lit,
        "a closed body without a mark has to take light away: {dark} of {lit}"
    );
    renderer.world_mut().insert(ball, mark);
    let again = in_shadow(&scene, &mut renderer);
    assert!(
        again > 1.2 * dark,
        "the mark is back, but the light is {again} and was {dark} without it"
    );
}
