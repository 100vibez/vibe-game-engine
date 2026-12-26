//! A lamp and its glowing bulb are one light for the probes (REQ-RND-102).

use vibe_engine::math::Vec3;
use vibe_engine::prelude::Entity;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, IndirectLight, LampShadows, Material, PointLight, RenderConfig,
};
use vibe_engine::scene::{ComponentData, EntityIdMap, SceneBuilderExt};

use crate::common::*;

const LAMP: Vec3 = Vec3::new(0.0, 2.4, 0.0);
/// A place on the floor.
const FLOOR: Vec3 = Vec3::new(1.5, 0.0, 0.5);

/// A closed grey room with a lamp and a ball beside it that sends out as much light, and a
/// renderer of it.
fn room(mark: Option<serde_json::Value>, bulb: bool) -> (TestScene, Option<HeadlessRenderer>) {
    let scene = room_of(mark, bulb.then_some(0.1));
    let renderer = dark_renderer(&scene);
    (scene, renderer)
}

/// The room, with a ball of a radius.
fn room_of(mark: Option<serde_json::Value>, ball: Option<f32>) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(-2.7, 3.3, 2.7), Vec3::new(1.0, 0.4, 0.0));
    let grey = Material {
        roughness: 1.0,
        ..matte(0.5, 0.5, 0.5)
    };
    for side in [Vec3::X, Vec3::Y, Vec3::Z] {
        for way in [-3.25, 3.25] {
            let size = Vec3::splat(7.0) - side * 6.5;
            scene.cube(Vec3::Y * 3.0 + side * way, size, grey.clone());
        }
    }
    let light = PointLight::new(Vec3::ONE, 1000.0)
        .with_intensity(60.0)
        .with_shadows(true);
    let lamp = scene.doc.spawn("Lamp").position_vec(LAMP);
    let _ = lamp.component("PointLight", &light).build();
    if let Some(radius) = ball {
        let glass = Material {
            emissive: Vec3::ONE,
            emissive_intensity: 60.0 / (std::f32::consts::PI * radius * radius),
            ..matte(0.0, 0.0, 0.0)
        };
        let ball = scene.doc.spawn_sphere().position_vec(LAMP + Vec3::Y * 0.2);
        let _ = ball.uniform_scale(2.0 * radius).material(glass).build();
        if let Some(mark) = mark {
            let ball = scene.doc.entities.last_mut().expect("the ball");
            ball.components
                .insert("GlowOfLamp".into(), ComponentData(mark));
        }
    }
    scene
}

/// A renderer that shows only light that bounced and what glows.
fn dark_renderer(scene: &TestScene) -> Option<HeadlessRenderer> {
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
    Some(renderer)
}

fn on_floor(scene: &TestScene, renderer: &mut HeadlessRenderer, frames: u32) -> f32 {
    renderer.run(frames).expect("frames should render");
    let image = renderer.render_hdr(1).expect("a frame should render");
    let (x, y) = scene.pixel(FLOOR, WIDTH, HEIGHT);
    image.get_pixel(x, y).0[1]
}

fn lamp_of(renderer: &mut HeadlessRenderer) -> Entity {
    let world = renderer.world_mut();
    let mut lamps = world.query::<(Entity, &PointLight)>();
    lamps.iter(world).next().expect("the lamp").0
}

#[test]
fn req_rnd_102_a_lamp_and_its_bulb_are_one_light() {
    let (scene, renderer) = room(None, false);
    let mut renderer = require_gpu!(renderer);
    let alone = on_floor(&scene, &mut renderer, 80);
    drop(renderer);
    let light = |mark| {
        let (scene, renderer) = room(mark, true);
        on_floor(&scene, &mut renderer.expect("there is a GPU"), 80)
    };
    let found = light(None);
    assert!(
        (found / alone - 1.0).abs() < 0.05,
        "{found}, lamp alone {alone}"
    );
    // The author says that the glow is a light of its own.
    let both = light(Some(serde_json::json!({ "lamp": null })));
    assert!(both > 1.3 * alone, "{both}, lamp alone {alone}");
}

#[test]
fn req_rnd_102_a_bulb_lights_by_itself_while_its_lamp_is_off() {
    let (scene, renderer) = room(None, true);
    let mut renderer = require_gpu!(renderer);
    let on = on_floor(&scene, &mut renderer, 80);
    let lamp = lamp_of(&mut renderer);
    let set = |renderer: &mut HeadlessRenderer, intensity| {
        let world = renderer.world_mut();
        world
            .get_mut::<PointLight>(lamp)
            .expect("the lamp")
            .intensity = intensity;
    };
    set(&mut renderer, 0.0);
    // The light that bounces is left: that of the glowing ball.
    let off = on_floor(&scene, &mut renderer, 300);
    assert!(off > 0.15 * on, "{off}, with the lamp {on}");
    set(&mut renderer, 60.0);
    let again = on_floor(&scene, &mut renderer, 300);
    assert!((again / on - 1.0).abs() < 0.05, "{again}, before {on}");
    assert!(renderer.world_mut().contains_resource::<EntityIdMap>());
}
