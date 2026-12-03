//! Shadow maps, contact shadows and shadow quality.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::QualityTier;
use vibe_engine::renderer::{DirectionalLight, PointLight, RenderPipelineConfig, SpotLight};
use vibe_engine::scene::SceneBuilderExt;

fn config(shadows: bool) -> RenderPipelineConfig {
    let mut config = RenderPipelineConfig::default();
    config.features.shadows = shadows;
    config
}

/// A floating cube lit from straight above, so its shadow is right below it.
fn floating_cube(center: Vec3, eye: Vec3) -> TestScene {
    let mut scene = TestScene::with_floor(eye, Vec3::ZERO);
    scene.sun(
        DirectionalLight::new(Vec3::new(0.001, -1.0, 0.0).normalize(), Vec3::ONE)
            .with_intensity(2.0)
            .with_shadows(true),
    );
    scene.cube(
        center + Vec3::Y * 2.5,
        Vec3::splat(2.0),
        matte(0.8, 0.2, 0.2),
    );
    scene
}

#[test]
fn shadows_darken_only_the_covered_ground() {
    let scene = floating_cube(Vec3::ZERO, Vec3::new(0.0, 4.0, 12.0));
    let off = require_gpu!(scene.shoot("shadow_off", &config(false), 1));
    let on = require_gpu!(scene.shoot("shadow_on", &config(true), 1));
    let open = Vec3::new(5.0, 0.0, 0.0);
    assert!(
        on.luma(Vec3::ZERO) < off.luma(Vec3::ZERO) - 0.1,
        "no shadow under the cube"
    );
    assert!(
        (on.luma(open) - off.luma(open)).abs() < 0.02,
        "open ground changed"
    );
}

#[test]
fn shadows_work_far_from_the_world_origin() {
    // The camera looks at the origin, so this does not depend on its rotation.
    let place = Vec3::new(0.0, 0.0, 25.0);
    let mut scene = floating_cube(place, Vec3::new(0.0, 5.0, 38.0));
    scene
        .doc
        .spawn_plane()
        .position(0.0, 0.001, 25.0)
        .scale(60.0, 1.0, 60.0)
        .material(matte(0.5, 0.5, 0.5))
        .build();
    let off = require_gpu!(scene.shoot("shadow_far_off", &config(false), 1));
    let on = require_gpu!(scene.shoot("shadow_far_on", &config(true), 1));
    assert!(
        on.luma(place) < off.luma(place) - 0.1,
        "no shadow 25 m from the origin"
    );
}

#[test]
fn shadow_quality_tiers_differ() {
    let scene = floating_cube(Vec3::ZERO, Vec3::new(0.0, 4.0, 12.0));
    let shoot = |name: &str, tier| {
        let mut config = config(true);
        config.quality.shadows = tier;
        scene.shoot(name, &config, 1)
    };
    let low = require_gpu!(shoot("shadow_low", QualityTier::Low));
    let ultra = require_gpu!(shoot("shadow_ultra", QualityTier::Ultra));
    let changed = low.changed_pixels(&ultra);
    assert!(changed > 20, "Low and Ultra differ in {changed} pixels");
}

#[test]
fn point_lights_cast_shadows() {
    let shoot = |name: &str, cast: bool| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
        let light = PointLight::new(Vec3::ONE, 12.0)
            .with_intensity(30.0)
            .with_shadows(cast);
        scene
            .doc
            .spawn("Point")
            .position(0.0, 6.0, 0.0)
            .component("PointLight", &light)
            .build();
        scene.cube(Vec3::Y * 2.5, Vec3::splat(2.0), matte(0.8, 0.2, 0.2));
        scene.shoot(name, &config(true), 1)
    };
    let off = require_gpu!(shoot("point_shadow_off", false));
    let on = require_gpu!(shoot("point_shadow_on", true));
    assert!(
        on.luma(Vec3::ZERO) < off.luma(Vec3::ZERO) - 0.05,
        "no shadow from a point light"
    );
    let open = Vec3::new(5.0, 0.0, 0.0);
    let change = (on.luma(open) - off.luma(open)).abs();
    assert!(change < 0.01, "lit ground changed by {change}");
}

#[test]
fn spot_lights_cast_shadows() {
    let shoot = |name: &str, cast: bool| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
        let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 12.0, 0.6)
            .with_intensity(30.0)
            .with_shadows(cast);
        scene
            .doc
            .spawn("Spot")
            .position(0.0, 6.0, 0.0)
            .component("SpotLight", &light)
            .build();
        scene.cube(Vec3::Y * 2.5, Vec3::splat(2.0), matte(0.8, 0.2, 0.2));
        scene.shoot(name, &config(true), 1)
    };
    let off = require_gpu!(shoot("spot_shadow_off", false));
    let on = require_gpu!(shoot("spot_shadow_on", true));
    assert!(
        on.luma(Vec3::ZERO) < off.luma(Vec3::ZERO) - 0.05,
        "no shadow from a spot light"
    );
    let open = Vec3::new(2.6, 0.0, 0.0);
    let change = (on.luma(open) - off.luma(open)).abs();
    assert!(change < 0.01, "lit ground changed by {change}");
}

#[test]
fn light_pointing_straight_down_casts_shadows() {
    let shoot = |name: &str, on: bool| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_shadows(true));
        scene.cube(Vec3::Y * 2.5, Vec3::splat(2.0), matte(0.8, 0.2, 0.2));
        scene.shoot(name, &config(on), 1)
    };
    let off = require_gpu!(shoot("shadow_down_off", false));
    let on = require_gpu!(shoot("shadow_down_on", true));
    assert!(on.luma(Vec3::ZERO) < off.luma(Vec3::ZERO) - 0.05);
}

#[test]
fn shadow_belongs_to_the_light_that_casts_it() {
    // A red light without shadows comes first, then a blue one with shadows.
    let shoot = |name: &str, on: bool| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 12.0), Vec3::ZERO);
        let down = Vec3::new(0.001, -1.0, 0.0).normalize();
        scene.sun(DirectionalLight::new(down, Vec3::X).with_intensity(2.0));
        scene.sun(
            DirectionalLight::new(down, Vec3::Z)
                .with_intensity(2.0)
                .with_shadows(true),
        );
        scene.cube(Vec3::Y * 2.5, Vec3::splat(2.0), matte(0.5, 0.5, 0.5));
        scene.shoot(name, &config(on), 1)
    };
    let off = require_gpu!(shoot("shadow_owner_off", false));
    let on = require_gpu!(shoot("shadow_owner_on", true));
    let lost = off.color(Vec3::ZERO) - on.color(Vec3::ZERO);
    assert!(lost.z > 0.05, "blue light casts no shadow: {lost}");
    assert!(lost.x < 0.02, "red light is shadowed too: {lost}");
}

#[test]
fn contact_shadows_add_detail_the_shadow_map_misses() {
    // Cubes smaller than a texel of the low quality shadow map.
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 0.5, 1.0), Vec3::ZERO);
    let direction = Vec3::new(-1.0, -1.0, 0.0).normalize();
    scene.sun(
        DirectionalLight::new(direction, Vec3::ONE)
            .with_intensity(5.0)
            .with_shadows(true),
    );
    for x in -2..=2 {
        let position = Vec3::new(x as f32 * 0.2, 0.025, 0.0);
        scene.cube(position, Vec3::splat(0.05), matte(0.5, 0.5, 0.5));
    }
    let mut low = config(true);
    low.quality.shadows = QualityTier::Low;
    let plain = require_gpu!(scene.shoot("contact_off", &low, 1));
    low.features.contact_shadows = true;
    let contact = require_gpu!(scene.shoot("contact_on", &low, 1));

    let open = Vec3::new(0.0, 0.0, 0.4);
    let change = plain.luma(open) - contact.luma(open);
    assert!(change.abs() < 0.01, "open ground changed by {change}");
    let beside = Vec3::new(-0.04, 0.0, 0.0);
    let darker = plain.luma(beside) - contact.luma(beside);
    assert!(darker > 0.02, "no contact shadow beside the cube: {darker}");
}

#[test]
fn point_light_shadows_reach_every_side() {
    // Four walls around a light, with a small cube between the light and each.
    let directions = [Vec3::X, Vec3::NEG_X, Vec3::NEG_Z, Vec3::NEG_Y];
    let shoot = |name: &str, cast: bool| {
        let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 9.0), Vec3::ZERO);
        let light = PointLight::new(Vec3::ONE, 12.0)
            .with_intensity(20.0)
            .with_shadows(cast);
        scene
            .doc
            .spawn("Point")
            .component("PointLight", &light)
            .build();
        for direction in directions {
            let wall = Vec3::splat(6.0) - direction.abs() * 5.8;
            scene.cube(direction * 3.1, wall, matte(0.5, 0.5, 0.5));
            scene.cube(direction * 1.5, Vec3::splat(0.5), matte(0.5, 0.5, 0.5));
        }
        scene.shoot(name, &config(true), 1)
    };
    let off = require_gpu!(shoot("point_sides_off", false));
    let on = require_gpu!(shoot("point_sides_on", true));
    for direction in directions {
        // Beside the cube as seen from the camera, but still in its shadow.
        let shadow = direction * 3.0 + (Vec3::ONE - direction.abs()) * 0.35;
        let lit = direction * 3.0 + (Vec3::ONE - direction.abs()) * 1.5;
        let darker = off.luma(shadow) - on.luma(shadow);
        let change = (off.luma(lit) - on.luma(lit)).abs();
        assert!(darker > 0.04, "no shadow towards {direction}: {darker}");
        assert!(
            change < 0.02,
            "lit wall towards {direction} changed by {change}"
        );
    }
}

// REQ-RND-003, criterion 3
#[test]
fn directional_shadows_turn_with_the_light_entity() {
    // Without rotation the shadow falls to the left of the cube. A quarter turn
    // around Y moves it towards the camera.
    let shoot = |name: &str, degrees: f32| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 8.0, 10.0), Vec3::ZERO);
        let light = DirectionalLight::new(Vec3::new(-1.0, -1.0, 0.0), Vec3::ONE)
            .with_intensity(3.0)
            .with_shadows(true);
        scene
            .doc
            .spawn("Sun")
            .rotation_degrees(0.0, degrees, 0.0)
            .component("DirectionalLight", &light)
            .build();
        scene.cube(Vec3::Y * 3.0, Vec3::ONE, matte(0.8, 0.2, 0.2));
        scene.shoot(name, &config(true), 1)
    };
    let (left, front) = (Vec3::new(-3.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 3.0));
    let straight = require_gpu!(shoot("sun_straight", 0.0));
    let turned = require_gpu!(shoot("sun_turned", 90.0));
    assert!(straight.luma(left) < straight.luma(front) - 0.05);
    let (left, front) = (turned.luma(left), turned.luma(front));
    assert!(front < left - 0.05, "left {left}, front {front}");
}
