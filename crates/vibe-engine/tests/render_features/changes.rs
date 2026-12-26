//! Scenes that change while they are drawn: what is kept between frames must follow.

use crate::common::*;
use crate::post_processing::edge_scene;
use vibe_engine::core::Transform;
use vibe_engine::ecs::{Entity, With};
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AutoExposure, DirectionalLight, Exposure, IndirectLight, Material, Mesh, RenderConfig,
    Smoothing,
};

const LEFT: Vec3 = Vec3::new(-3.0, 0.0, 0.0);
const RIGHT: Vec3 = Vec3::new(3.0, 0.0, 0.0);
const ABOVE: Vec3 = Vec3::new(0.0, 2.5, 0.0);

/// A floor with a cube above it on the left, and a light from straight above.
fn shadow_scene(material: Material) -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 6.0, 14.0), Vec3::ZERO);
    let down = Vec3::new(0.001, -1.0, 0.0).normalize();
    scene.sun(DirectionalLight::new(down, Vec3::ONE).with_shadows(true));
    scene.cube(LEFT + ABOVE, Vec3::splat(1.5), material);
    scene
}

fn shadows() -> RenderConfig {
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    config
}

/// The mesh that is highest above the floor.
fn highest(renderer: &mut HeadlessRenderer) -> Entity {
    let world = renderer.world_mut();
    let mut query = world.query_filtered::<(Entity, &Transform), With<Mesh>>();
    let entities = query.iter(world);
    let highest = entities.max_by(|a, b| a.1.position.y.total_cmp(&b.1.position.y));
    highest.expect("there are meshes").0
}

fn move_to(renderer: &mut HeadlessRenderer, entity: Entity, place: Vec3) {
    let world = renderer.world_mut();
    let mut transform = world.get_mut::<Transform>(entity).expect("it has a place");
    transform.position = place;
}

fn change_material(
    renderer: &mut HeadlessRenderer,
    entity: Entity,
    change: impl Fn(&mut Material),
) {
    let world = renderer.world_mut();
    let mut material = world
        .get_mut::<Material>(entity)
        .expect("it has a material");
    change(&mut material);
}

fn is_dark(scene: &TestScene, renderer: &mut HeadlessRenderer, place: Vec3) -> bool {
    let shot = scene.shoot_with(renderer, "changes", 1);
    shot.luma(place) < shot.luma(Vec3::new(0.0, 0.0, 4.0)) - 0.1
}

#[test]
fn a_material_that_changes_is_drawn_anew() {
    let scene = shadow_scene(matte(0.8, 0.1, 0.1));
    let mut renderer = require_gpu!(scene.renderer(&shadows()));
    let front = LEFT + ABOVE + Vec3::new(0.0, 0.0, 0.75);
    let red = scene
        .shoot_with(&mut renderer, "material_red", 3)
        .color(front);
    let cube = highest(&mut renderer);
    change_material(&mut renderer, cube, |m| {
        m.base_color = Vec4::new(0.1, 0.1, 0.8, 1.0);
    });
    let blue = scene
        .shoot_with(&mut renderer, "material_blue", 1)
        .color(front);
    assert!(red.x > red.z && blue.z > blue.x, "{red} became {blue}");
}

// REQ-RND-018
#[test]
fn an_object_that_has_just_stopped_keeps_its_shadow_when_the_scene_changes() {
    let scene = shadow_scene(matte(0.5, 0.5, 0.5));
    let mut renderer = require_gpu!(scene.renderer(&shadows()));
    renderer.run(3).expect("frames should render");
    let cube = highest(&mut renderer);
    move_to(&mut renderer, cube, RIGHT + ABOVE);
    renderer.run(3).expect("frames should render");
    // Another object gets another colour, so that the table is made anew.
    let world = renderer.world_mut();
    let mut meshes = world.query_filtered::<Entity, With<Mesh>>();
    let floor = meshes.iter(world).find(|entity| *entity != cube);
    let floor = floor.expect("there is a floor");
    change_material(&mut renderer, floor, |m| m.roughness = 0.8);
    // Until long after the cube counts as a still object again.
    for pause in [1, 1, 1, 20, 20] {
        assert!(
            is_dark(&scene, &mut renderer, RIGHT),
            "the cube lost its shadow"
        );
        renderer.run(pause).expect("frames should render");
    }
}

// REQ-RND-018
#[test]
fn an_object_that_has_stopped_keeps_its_shadow_while_another_one_moves() {
    let scene = shadow_scene(matte(0.5, 0.5, 0.5));
    let mut renderer = require_gpu!(scene.renderer(&shadows()));
    renderer.run(3).expect("frames should render");
    let cube = highest(&mut renderer);
    let world = renderer.world_mut();
    let mut meshes = world.query_filtered::<Entity, With<Mesh>>();
    let floor = meshes.iter(world).find(|entity| *entity != cube);
    let floor = floor.expect("there is a floor");
    move_to(&mut renderer, cube, RIGHT + ABOVE);
    // The floor never stops, and the cube becomes a still object in the meantime.
    for frame in 1..=40 {
        let aside = Vec3::X * 0.001 * frame as f32;
        move_to(&mut renderer, floor, aside);
        renderer.run(1).expect("a frame should render");
        if frame % 10 == 0 {
            move_to(&mut renderer, floor, aside * 1.01);
            assert!(is_dark(&scene, &mut renderer, RIGHT), "frame {frame}");
        }
    }
}

// REQ-RND-018
#[test]
fn shadows_are_right_when_they_are_switched_on_again() {
    let scene = shadow_scene(matte(0.5, 0.5, 0.5));
    let mut renderer = require_gpu!(scene.renderer(&shadows()));
    assert!(is_dark(&scene, &mut renderer, LEFT), "no shadow at first");
    let switch = |renderer: &mut HeadlessRenderer, on: bool| {
        let world = renderer.world_mut();
        for mut light in world.query::<&mut DirectionalLight>().iter_mut(world) {
            light.cast_shadows = on;
        }
    };
    switch(&mut renderer, false);
    renderer.run(1).expect("a frame should render");
    let cube = highest(&mut renderer);
    move_to(&mut renderer, cube, RIGHT + ABOVE);
    renderer.run(40).expect("frames should render");
    switch(&mut renderer, true);
    assert!(
        is_dark(&scene, &mut renderer, RIGHT),
        "no shadow at the new place"
    );
    assert!(
        !is_dark(&scene, &mut renderer, LEFT),
        "the old shadow is back"
    );
}

// REQ-RND-018
#[test]
fn the_shadow_follows_the_alpha_of_a_material() {
    // Opaque, then completely cut away.
    let scene = shadow_scene(Material {
        alpha_cutoff: Some(0.5),
        ..matte(0.5, 0.5, 0.5)
    });
    let mut renderer = require_gpu!(scene.renderer(&shadows()));
    assert!(is_dark(&scene, &mut renderer, LEFT), "no shadow at first");
    let cube = highest(&mut renderer);
    change_material(&mut renderer, cube, |m| m.base_color.w = 0.2);
    assert!(
        !is_dark(&scene, &mut renderer, LEFT),
        "something invisible has a shadow"
    );
}

// REQ-RND-020
#[test]
fn a_panel_that_begins_to_glow_lights_the_scene() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.0));
    scene.cube(
        Vec3::Y * 1.5,
        Vec3::new(3.0, 0.2, 3.0),
        glowing(Vec3::ONE, 0.0),
    );
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = require_gpu!(scene.renderer(&config));
    show_bounced_light_at_once(&mut renderer);
    let place = Vec3::new(0.0, 0.0, 0.5);
    let dark = scene.shoot_with(&mut renderer, "panel_off", 12).luma(place);
    let panel = highest(&mut renderer);
    change_material(&mut renderer, panel, |m| m.emissive_intensity = 5.0);
    // The scene of the rays is prepared in the background.
    let mut lit = dark;
    for _ in 0..20 {
        lit = scene.shoot_with(&mut renderer, "panel_on", 4).luma(place);
        if lit > dark + 0.1 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the panel glows, and the floor went from {dark} to {lit}");
}

// REQ-RND-021
#[test]
fn what_is_seen_through_a_moving_hole_does_not_smear() {
    // A pane that is cut away completely moves in front of a bar that stands still.
    let shoot = |moves: bool| {
        let mut scene = edge_scene(0.0);
        let pane = Material {
            alpha_cutoff: Some(0.5),
            base_color: Vec4::new(1.0, 1.0, 1.0, 0.2),
            ..matte(1.0, 1.0, 1.0)
        };
        scene.cube(Vec3::new(0.0, 50.0, 1.0), Vec3::new(6.0, 106.0, 0.1), pane);
        let mut config = RenderConfig::default();
        config.smoothing = Smoothing::Temporal;
        let mut renderer = scene.renderer(&config)?;
        renderer.run(16).expect("frames should render");
        let pane = highest(&mut renderer);
        for step in 1..=16 {
            let side = if moves { step as f32 * 0.05 } else { 0.0 };
            move_to(&mut renderer, pane, Vec3::new(side, 50.0, 1.0));
            renderer.run(1).expect("a frame should render");
        }
        let side = if moves { 0.85 } else { 0.0 };
        move_to(&mut renderer, pane, Vec3::new(side, 50.0, 1.0));
        Some(scene.shoot_with(&mut renderer, &format!("hole_{moves}"), 1))
    };
    let still = require_gpu!(shoot(false));
    let moving = shoot(true).expect("there is a GPU");
    let difference = still.difference(&moving);
    assert!(difference < 0.0005, "the picture changes by {difference}");
}

/// Changes the size of the picture and back, which builds the render graph anew.
fn resize(renderer: &mut HeadlessRenderer) {
    renderer.resize(WIDTH / 2, HEIGHT / 2);
    renderer.resize(WIDTH, HEIGHT);
}

// REQ-RND-020
#[test]
fn indirect_light_stays_when_the_size_of_the_window_changes() {
    // A panel that glows lights the floor. The rest is dark.
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.0));
    let glow = glowing(Vec3::ONE, 20.0);
    scene.cube(Vec3::new(0.0, 1.5, -2.0), Vec3::new(4.0, 2.0, 0.5), glow);
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = require_gpu!(scene.renderer(&config));
    let before = scene.shoot_with(&mut renderer, "resize_light_before", 24);
    let next = scene.shoot_with(&mut renderer, "resize_light_next", 1);
    resize(&mut renderer);
    let after = scene.shoot_with(&mut renderer, "resize_light_after", 1);
    let usual = before.difference(&next);
    let change = next.difference(&after);
    assert!(
        change < 2.0 * usual + 0.001,
        "the picture changed by {change}, and by {usual} without a new size"
    );
}

// REQ-RND-023
#[test]
fn the_exposure_stays_when_the_size_of_the_window_changes() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 6.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(1.0));
    let mut config = RenderConfig::default();
    config.exposure = Exposure::Adapting(AutoExposure::default());
    let mut renderer = require_gpu!(scene.renderer(&config));
    renderer.run(2).expect("frames should render");
    let world = renderer.world_mut();
    let mut suns = world.query::<&mut DirectionalLight>();
    for mut sun in suns.iter_mut(world) {
        sun.intensity = 16.0;
    }
    // The eyes are not used to the light yet, and a new size must not change that.
    let before = scene.shoot_with(&mut renderer, "resize_exposure_before", 1);
    resize(&mut renderer);
    let after = scene.shoot_with(&mut renderer, "resize_exposure_after", 1);
    let (before, after) = (before.luma(Vec3::ZERO), after.luma(Vec3::ZERO));
    assert!((before - after).abs() < 0.05, "{before} became {after}");
}
