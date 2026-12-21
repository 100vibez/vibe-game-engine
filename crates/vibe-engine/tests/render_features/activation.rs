//! REQ-CORE-028: compare each suspension frame with removal, and the first
//! frame back with a fresh object at the edited place.

use crate::common::*;
use image::RgbaImage;
use vibe_engine::core::{Parent, Transform};
use vibe_engine::ecs::{Entity, World};
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    DirectionalLight, LampShadows, Mesh, PointLight, QualityTier, RenderConfig, Skybox, Smoothing,
    SpotLight, Sprite, SunShadows, TextInWorld, TextLook,
};

fn delta(a: &RgbaImage, b: &RgbaImage) -> u8 {
    assert_eq!(a.dimensions(), b.dimensions());
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .expect("pixels")
}

fn compare(actual: &mut HeadlessRenderer, control: &mut HeadlessRenderer) -> RgbaImage {
    let image = actual.render(1).expect("frame");
    let reference = control.render(1).expect("control frame");
    let difference = delta(&image, &reference);
    assert!(difference <= 1, "largest channel difference {difference}");
    image
}

type Spawn = fn(&mut World, Entity);

fn branch(world: &mut World, spawn: Spawn, x: f32) -> Entity {
    let parent = world.spawn(Transform::from_position(Vec3::X * x));
    spawn(world, parent);
    parent
}

fn switch(actual: &mut HeadlessRenderer, control: &mut HeadlessRenderer, spawn: Spawn) {
    let parent = branch(actual.world_mut(), spawn, -0.5);
    let disposable = branch(control.world_mut(), spawn, -0.5);
    compare(actual, control);
    let before = compare(actual, control);
    actual.world_mut().set_active(parent, false);
    assert!(control.world_mut().despawn(disposable));
    let first = compare(actual, control);
    assert!(
        delta(&before, &first) > 1,
        "the branch must affect the picture"
    );
    actual
        .world_mut()
        .get_mut::<Transform>(parent)
        .expect("retained")
        .position
        .x = 0.75;
    compare(actual, control);
    let off = compare(actual, control);
    actual.world_mut().set_active(parent, true);
    let fresh = branch(control.world_mut(), spawn, 0.75);
    let back = compare(actual, control);
    assert!(delta(&off, &back) > 1, "the branch must return");
    assert!(actual.world_mut().despawn(parent));
    assert!(control.world_mut().despawn(fresh));
    compare(actual, control);
}

fn above_floor() -> Transform {
    Transform::from_position(Vec3::Y * 2.0)
}

fn opaque(world: &mut World, parent: Entity) {
    world.spawn((
        Parent(parent),
        above_floor(),
        Mesh::cube(),
        glowing(Vec3::X, 1.0),
    ));
}

fn transparent(world: &mut World, parent: Entity) {
    let mut glass = glowing(Vec3::Z, 1.0);
    glass.base_color.w = 0.5;
    world.spawn((Parent(parent), above_floor(), Mesh::cube(), glass));
}

fn sprite(world: &mut World, parent: Entity) {
    let sprite = Sprite {
        pixels_per_unit: 1.0,
        ..Default::default()
    };
    world.spawn((Parent(parent), above_floor(), sprite));
}

fn label(world: &mut World, parent: Entity) {
    let text = TextInWorld::new("ON")
        .with_look(TextLook::new(0.7))
        .shining(1.0);
    world.spawn((Parent(parent), above_floor(), text));
}

fn stage() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 10.0), Vec3::Y);
    scene.cube(Vec3::new(1.8, 1.0, 0.0), Vec3::ONE, matte(0.5, 0.3, 0.1));
    scene
}

#[test]
fn req_core_028_picture_geometry_sprites_and_text_match_removal_and_fresh_spawn() {
    let scene = stage();
    let mut config = RenderConfig::default();
    let mut actual = require_gpu!(scene.renderer(&config));
    let mut control = require_gpu!(scene.renderer(&config));
    for spawn in [opaque as Spawn, transparent, sprite, label] {
        switch(&mut actual, &mut control, spawn);
    }
    config.smoothing = Smoothing::Temporal;
    let config = scene.with_light(&config);
    actual.set_config(config.clone());
    control.set_config(config);
    switch(&mut actual, &mut control, opaque);
}

fn point(world: &mut World, parent: Entity) {
    let light = PointLight::new(Vec3::X, 12.0)
        .with_intensity(30.0)
        .with_shadows(true);
    world.spawn((
        Parent(parent),
        Transform::from_position(Vec3::Y * 5.0),
        light,
    ));
}

fn spot(world: &mut World, parent: Entity) {
    let light = SpotLight::new(Vec3::NEG_Y, Vec3::Z, 12.0, 0.7)
        .with_intensity(30.0)
        .with_shadows(true);
    world.spawn((
        Parent(parent),
        Transform::from_position(Vec3::Y * 5.0),
        light,
    ));
}

fn directional(world: &mut World, parent: Entity) {
    world.spawn((
        Parent(parent),
        Transform::default(),
        sun_light().with_shadows(true),
    ));
}

#[test]
fn req_core_028_picture_lights_and_shadows_match_removal_and_fresh_spawn() {
    let mut scene = stage();
    scene.sun(DirectionalLight::default().with_intensity(0.0));
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::Low),
        lamp_shadows: LampShadows::of(QualityTier::Low),
        ..Default::default()
    };
    let mut actual = require_gpu!(scene.renderer(&config));
    let mut control = require_gpu!(scene.renderer(&config));
    for spawn in [point as Spawn, spot, directional] {
        switch(&mut actual, &mut control, spawn);
    }
    branch(actual.world_mut(), directional, 0.0);
    branch(control.world_mut(), directional, 0.0);
    switch(&mut actual, &mut control, opaque);
}

#[test]
fn req_core_028_picture_last_lamp_and_sky_match_the_fallback() {
    let scene = stage();
    let mut actual = require_gpu!(scene.renderer(&RenderConfig::default()));
    let mut control = require_gpu!(scene.renderer(&RenderConfig::default()));
    switch(&mut actual, &mut control, point);
    actual.set_config(RenderConfig::default());
    control.set_config(RenderConfig::default());
    switch(&mut actual, &mut control, |world, parent| {
        world.spawn((
            Parent(parent),
            Transform::default(),
            Skybox::procedural().with_intensity(0.0),
        ));
    });
}

#[test]
fn req_core_028_picture_an_initially_inactive_lamp_never_flashes() {
    let mut scene = stage();
    scene.sun(DirectionalLight::default().with_intensity(0.0));
    let config = RenderConfig {
        lamp_shadows: LampShadows::of(QualityTier::Low),
        ..Default::default()
    };
    let mut actual = require_gpu!(scene.renderer(&config));
    let mut control = require_gpu!(scene.renderer(&config));
    let parent = branch(actual.world_mut(), spot, 0.0);
    assert!(actual.world_mut().start_inactive(parent));
    let dark = compare(&mut actual, &mut control);
    compare(&mut actual, &mut control);
    actual.world_mut().set_active(parent, true);
    branch(control.world_mut(), spot, 0.0);
    let lit = compare(&mut actual, &mut control);
    assert!(delta(&dark, &lit) > 1);
}

/// A white metal floor reflects the red wall only when the probe is present.
#[test]
fn req_core_028_picture_a_suspended_reflection_probe_matches_removal() {
    use vibe_engine::renderer::ReflectionProbe;
    let mut scene = TestScene::new(Vec3::new(0.0, 1.5, 2.5), Vec3::ZERO);
    scene.sun(DirectionalLight::default().with_intensity(0.0));
    scene.cube(
        Vec3::NEG_Y * 0.25,
        Vec3::new(7.0, 0.5, 7.0),
        mirror(Vec3::ONE),
    );
    scene.cube(
        Vec3::new(0.0, 1.5, -3.25),
        Vec3::new(7.0, 3.0, 0.5),
        glowing(Vec3::X, 1.0),
    );
    let mut actual = require_gpu!(scene.renderer(&RenderConfig::default()));
    let mut control = require_gpu!(scene.renderer(&RenderConfig::default()));
    let probe: Spawn = |world, parent| {
        let middle = Transform::from_position(Vec3::Y * 1.5);
        world.spawn((Parent(parent), middle, ReflectionProbe::new(6.0, 3.0, 6.0)));
    };
    let kept = branch(actual.world_mut(), probe, 0.0);
    let removed = branch(control.world_mut(), probe, 0.0);
    actual.run(20).expect("settled reflection");
    control.run(20).expect("settled control");
    let with = compare(&mut actual, &mut control);
    actual.world_mut().set_active(kept, false);
    assert!(control.world_mut().despawn(removed));
    let without = compare(&mut actual, &mut control);
    assert!(delta(&with, &without) > 1);
    compare(&mut actual, &mut control);
    actual.world_mut().set_active(kept, true);
    branch(control.world_mut(), probe, 0.0);
    compare(&mut actual, &mut control);
    actual.run(20).expect("restored reflection");
    control.run(20).expect("fresh reflection");
    let back = compare(&mut actual, &mut control);
    assert!(delta(&without, &back) > 1);
}
