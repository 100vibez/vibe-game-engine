//! REQ-DEMO-014, criteria 5, 6 and 8. No fetched files or window. Without a GPU the tests are
//! skipped, unless `VIBE_REQUIRE_GPU` is set, as in the workflow `Full tests`.

#[path = "../../../crates/vibe-engine/tests/gpu_driver/mod.rs"]
mod gpu_driver;
#[path = "pictures/shadows.rs"]
mod shadows;

use vibe_demo::bindings::default_bindings;
use vibe_demo::components::{Lever, PoweredLight};
use vibe_demo::{DemoPlugin, Player};
use vibe_engine::advanced::Uuid;
use vibe_engine::core::{App, Clock, FixedTime, KeyCode, Parent, Transform, WindowReport};
use vibe_engine::ecs::{Entity, World};
use vibe_engine::math::Vec3;
use vibe_engine::physics::{Collider, RigidBodyType};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Camera, DirectionalLight, Exposure, IndirectLight, LampShadows, Material, Mesh, PointLight,
    QualityTier, RenderConfig, Smoothing, SpotLight,
};
use vibe_engine::scene::{EntityRef, SceneBuilderExt, SceneDocument};
use vibe_engine::Game;

const EYE: Vec3 = Vec3::new(0.0, 4.0, 10.0);
const X: [f32; 2] = [-2.5, 2.5];
const STEPS: [usize; 2] = [3, 6];

fn at(index: usize) -> Transform {
    Transform::from_position(Vec3::new(X[index], 4.0, 0.0))
}

fn material(color: Vec3) -> Material {
    Material {
        base_color: color.extend(1.0),
        metallic: 0.0,
        roughness: 0.8,
        ..Default::default()
    }
}

/// A lever, two always-visible fixtures, a block under each lamp and a floor
/// that receives the shadows. A zero sun prevents the fallback when dark.
fn stage() -> SceneDocument {
    let mut scene = SceneDocument::new("Power");
    scene
        .spawn("Eye")
        .position_vec(EYE)
        .looking_at(Vec3::Y * 2.0)
        .camera_perspective(55.0)
        .build();
    scene
        .spawn("Sun")
        .component(
            "DirectionalLight",
            &DirectionalLight::default().with_intensity(0.0),
        )
        .build();
    scene
        .spawn_plane()
        .scale(30.0, 1.0, 30.0)
        .material(material(Vec3::splat(0.6)))
        .build();
    scene
        .spawn("Lever")
        .position(0.0, 0.55, 0.0)
        .scale(0.25, 1.1, 0.3)
        .mesh_cube()
        .material(material(Vec3::Y))
        .build();
    for x in X {
        scene
            .spawn("Block")
            .position(x, 1.2, 0.0)
            .mesh_cube()
            .material(material(Vec3::ONE))
            .build();
        scene
            .spawn("Fixture")
            .position(x, 4.4, 0.0)
            .scale(1.0, 0.3, 0.4)
            .mesh_cube()
            .material(material(Vec3::ONE))
            .build();
    }
    scene
}

/// The renderer of a scene, or `None` when the machine has no GPU, which ends the test early.
fn renderer(scene: SceneDocument) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        exposure: Exposure::Fixed,
        smoothing: Smoothing::None,
        indirect_light: IndirectLight::SkyOnly,
        lamp_shadows: LampShadows::of(QualityTier::Medium),
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.1);
    gpu_driver::open(|| HeadlessRenderer::new(scene, config, 320, 180))
}

fn lamp(world: &mut World, index: usize) -> Entity {
    let light = if index == 0 {
        let point = PointLight::new(Vec3::X, 7.0)
            .with_intensity(30.0)
            .with_shadows(true);
        world.spawn((at(index), point))
    } else {
        let spot = SpotLight::new(Vec3::NEG_Y, Vec3::Z, 7.0, 0.9)
            .with_intensity(30.0)
            .with_shadows(true);
        world.spawn((at(index), spot))
    };
    let glow = Material {
        emissive: if index == 0 { Vec3::X } else { Vec3::Z },
        emissive_intensity: 3.0,
        ..material(Vec3::ZERO)
    };
    // Place the bulb above the source so it cannot hide the light from the floor.
    let bulb = Transform::from_position(Vec3::Y * 0.16).with_scale(Vec3::splat(0.26));
    world.spawn((Parent(light), bulb, Mesh::cube(), glow));
    light
}

/// The player faces the lever at head height, within reach. Delays lie
/// between step boundaries to avoid rounding.
fn game() -> (App, Entity, [Entity; 2]) {
    let mut app = Game::new()
        .resource(default_bindings())
        .plugin(DemoPlugin)
        .into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    let world = app.world_mut();
    let player = world.spawn((Player::default(), Transform::default()));
    let eye = world.spawn((Camera::default(), Transform::default()));
    world.set_parent(eye, player).expect("player camera");
    let lever = world.spawn((
        Transform::from_xyz(0.0, 0.0, -2.0),
        Lever::default(),
        RigidBodyType::Static,
        Collider::cuboid(0.1, 0.1, 0.1),
    ));
    let lever_ref = EntityRef::new(Uuid::nil(), lever);
    let lamps = [0, 1].map(|i| {
        let entity = lamp(world, i);
        world.insert(
            entity,
            PoweredLight {
                lever: lever_ref,
                delay: (STEPS[i] as f32 - 0.5) * step.as_secs_f32(),
                lit: false,
            },
        );
        entity
    });
    (app, lever, lamps)
}

fn pixels(renderer: &mut HeadlessRenderer) -> Vec<u8> {
    renderer.render(1).expect("a frame").into_raw()
}

fn difference(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .expect("pixels")
}

#[test]
fn req_demo_014_first_visible_frame_matches_a_freshly_spawned_lamp() {
    let (Some(mut actual), Some(mut control)) = (renderer(stage()), renderer(stage())) else {
        return;
    };
    let (mut app, lever, lamps) = game();
    let drawn = [0, 1].map(|i| lamp(actual.world_mut(), i));
    let mut previous = Vec::new();
    // Use in Update of frame 1 reaches the fixed step of frame 2.
    for frame in 0..=STEPS[1] + 4 {
        if frame == 1 || frame == 2 {
            app.world_mut().send_event(WindowReport::Key {
                key: KeyCode::E,
                pressed: frame == 1,
            });
        }
        app.update();
        let world = app.world();
        assert_eq!(
            world.get::<Lever>(lever).expect("lever").powered,
            frame >= 2
        );
        let step = frame.saturating_sub(2);
        for (i, &id) in lamps.iter().enumerate() {
            let lit = world.get::<PoweredLight>(id).expect("lamp").lit;
            assert_eq!(lit, step >= STEPS[i], "step {step}");
            let visible = world.is_active(id);
            assert_eq!(visible, step > STEPS[i], "step {step}");
            if frame == 0 {
                assert!(actual.world_mut().start_inactive(drawn[i]));
            } else if step == STEPS[i] + 1 {
                lamp(control.world_mut(), i);
            }
        }
        let picture = pixels(&mut actual);
        let reference = pixels(&mut control);
        assert!(difference(&picture, &reference) <= 1, "step {step}");
        let owners = shadows::owners(actual.world_mut(), EYE);
        assert_eq!(owners.len(), STEPS.iter().filter(|&&s| step > s).count());
        for (i, &id) in drawn.iter().enumerate() {
            assert_eq!(owners.contains(&id), step > STEPS[i]);
            if step == STEPS[i] + 1 {
                assert!(difference(&previous, &picture) > 1, "lamp {i}");
            }
            // The offscreen world's next boundary is at its next draw.
            let lit = world.get::<PoweredLight>(lamps[i]).expect("lamp").lit;
            actual.world_mut().set_active(id, lit);
        }
        previous = picture;
    }
}

#[test]
fn req_demo_014_fixtures_glow_light_and_allocated_shadows_are_visible() {
    let Some(mut shown) = renderer(stage()) else {
        return;
    };
    let dark = pixels(&mut shown);
    for i in [0, 1] {
        let light = lamp(shown.world_mut(), i);
        let lit = pixels(&mut shown);
        assert_eq!(shadows::owners(shown.world_mut(), EYE), [light]);
        let world = shown.world_mut();
        if let Some(mut point) = world.get_mut::<PointLight>(light) {
            point.cast_shadows = false;
        } else {
            world
                .get_mut::<SpotLight>(light)
                .expect("spot")
                .cast_shadows = false;
        }
        let unshadowed = pixels(&mut shown);
        assert!(
            lit.iter()
                .zip(&unshadowed)
                .any(|(&a, &b)| b.saturating_sub(a) > 10),
            "lamp {i} must darken its shadow"
        );
        shown.world_mut().remove::<PointLight>(light);
        shown.world_mut().remove::<SpotLight>(light);
        let glowing = pixels(&mut shown);
        assert!(difference(&glowing, &unshadowed) > 10, "light {i}");
        assert!(difference(&glowing, &dark) > 10, "glow {i}");
        assert!(shown.world_mut().despawn(light));
    }
    for (i, x) in X.into_iter().enumerate() {
        let mut scene = stage();
        scene
            .entities
            .retain(|e| e.name != "Fixture" || e.transform.position.x != x);
        let mut without = renderer(scene).expect("the GPU that drew the pictures above");
        assert!(difference(&dark, &pixels(&mut without)) > 10, "fixture {i}");
    }
}
