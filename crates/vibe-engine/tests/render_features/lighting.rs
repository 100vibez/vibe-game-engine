//! Light types, image-based lighting, sky and fog.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::skybox::Skybox;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, PointLight, RenderPipelineConfig, SpotLight,
};
use vibe_engine::scene::SceneBuilderExt;

const EYE: Vec3 = Vec3::new(0.0, 8.0, 10.0);

fn config() -> RenderPipelineConfig {
    RenderPipelineConfig::default()
}

/// A floor with only a very weak light, to compare other lights against.
fn dark_scene() -> TestScene {
    let mut scene = TestScene::with_floor(EYE, Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.001));
    scene
}

#[test]
fn directional_light_brightens_surfaces_facing_it() {
    let dark = require_gpu!(dark_scene().shoot("directional_off", &config(), 1));
    let mut scene = TestScene::with_floor(EYE, Vec3::ZERO);
    scene.sun(sun_light());
    let lit = require_gpu!(scene.shoot("directional_on", &config(), 1));
    assert!(lit.luma(Vec3::ZERO) > dark.luma(Vec3::ZERO) + 0.1);
}

#[test]
fn four_directional_lights_add_up() {
    let colors = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE];
    let mut previous = require_gpu!(dark_scene().shoot("directional_0", &config(), 1));
    for count in 1..=4 {
        let mut scene = dark_scene();
        for color in &colors[..count] {
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, *color).with_intensity(0.5));
        }
        // The weak light in dark_scene takes one slot, so stop at the limit.
        if count == 4 {
            break;
        }
        let shot = require_gpu!(scene.shoot(&format!("directional_{count}"), &config(), 1));
        let gain = shot.color(Vec3::ZERO) - previous.color(Vec3::ZERO);
        assert!(
            gain.dot(colors[count - 1]) > 0.02,
            "light {count} adds nothing: {gain}"
        );
        previous = shot;
    }
}

#[test]
fn point_light_is_local_and_coloured() {
    let dark = require_gpu!(dark_scene().shoot("point_off", &config(), 1));
    let mut scene = dark_scene();
    let light = PointLight::new(Vec3::X, 5.0).with_intensity(10.0);
    scene
        .doc
        .spawn("Point")
        .position(-3.0, 1.5, 0.0)
        .component("PointLight", &light)
        .build();
    let lit = require_gpu!(scene.shoot("point_on", &config(), 1));

    let near = lit.color(Vec3::new(-3.0, 0.0, 0.0)) - dark.color(Vec3::new(-3.0, 0.0, 0.0));
    let far = lit.color(Vec3::new(6.0, 0.0, 0.0)) - dark.color(Vec3::new(6.0, 0.0, 0.0));
    assert!(
        near.x > 0.1 && near.x > near.y + 0.05,
        "no red light nearby: {near}"
    );
    assert!(
        far.abs().max_element() < 0.01,
        "light leaks past its range: {far}"
    );
}

#[test]
fn spot_light_only_lights_its_cone() {
    let dark = require_gpu!(dark_scene().shoot("spot_off", &config(), 1));
    let mut scene = dark_scene();
    let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.5).with_intensity(20.0);
    scene
        .doc
        .spawn("Spot")
        .position(0.0, 4.0, 0.0)
        .component("SpotLight", &light)
        .build();
    let lit = require_gpu!(scene.shoot("spot_on", &config(), 1));

    let outside = Vec3::new(6.5, 0.0, 0.0);
    assert!(
        lit.luma(Vec3::ZERO) > dark.luma(Vec3::ZERO) + 0.1,
        "no light inside the cone"
    );
    assert!(
        (lit.luma(outside) - dark.luma(outside)).abs() < 0.01,
        "light outside the cone"
    );
}

// REQ-RND-003, criteria 1 and 2
#[test]
fn spot_light_turns_with_its_entity_and_parent() {
    // The light shines down and to the right. A quarter turn around Y makes it
    // shine down and away from the camera.
    let direction = Vec3::new(1.0, -1.0, 0.0);
    let shoot = |name: &str, own: f32, parent: f32| {
        let mut scene = dark_scene();
        let parent = scene
            .doc
            .spawn("Parent")
            .position(0.0, 3.0, 0.0)
            .rotation_degrees(0.0, parent, 0.0)
            .build();
        let light = SpotLight::new(direction, Vec3::ONE, 12.0, 0.3).with_intensity(40.0);
        scene
            .doc
            .spawn("Spot")
            .parent(parent)
            .rotation_degrees(0.0, own, 0.0)
            .component("SpotLight", &light)
            .build();
        scene.shoot(name, &config(), 1)
    };
    let (right, away) = (Vec3::new(3.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -3.0));
    let straight = require_gpu!(shoot("spot_straight", 0.0, 0.0));
    assert!(straight.luma(right) > straight.luma(away) + 0.1);
    for (name, own, parent) in [
        ("spot_turned", 90.0, 0.0),
        ("spot_parent_turned", 0.0, 90.0),
    ] {
        let turned = require_gpu!(shoot(name, own, parent));
        let (right, away) = (turned.luma(right), turned.luma(away));
        assert!(away > right + 0.1, "{name}: right {right}, away {away}");
    }
}

#[test]
fn ambient_light_brightens_everything() {
    let dark = require_gpu!(dark_scene().shoot("ambient_off", &config(), 1));
    let mut scene = dark_scene();
    let ambient = AmbientLight {
        color: Vec3::ONE,
        intensity: 1.0,
    };
    scene
        .doc
        .spawn("Ambient")
        .component("AmbientLight", &ambient)
        .build();
    let lit = require_gpu!(scene.shoot("ambient_on", &config(), 1));
    assert!(lit.luma(Vec3::ZERO) > dark.luma(Vec3::ZERO) + 0.05);
}

#[test]
fn metal_reflects_the_sky() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 6.0), Vec3::ZERO);
    scene.sphere(Vec3::ZERO, 3.0, mirror(Vec3::ONE));
    let shot = require_gpu!(scene.shoot("ibl_metal", &config(), 1));
    let up = shot.color(Vec3::new(0.0, 1.1, 0.9));
    let down = shot.color(Vec3::new(0.0, -1.1, 0.9));
    assert!(
        up.z > up.x + 0.05,
        "upper half does not show the blue sky: {up}"
    );
    assert!(
        (up - down).length() > 0.1,
        "reflection does not vary: {up} vs {down}"
    );
}

#[test]
fn white_surface_is_as_bright_as_the_sky_that_lights_it() {
    let mut scene = TestScene::new(Vec3::new(0.0, 3.0, 8.0), Vec3::new(0.0, 3.0, 0.0));
    scene.sun(sun_light().with_intensity(0.001));
    scene
        .doc
        .spawn_plane()
        .scale(60.0, 1.0, 60.0)
        .material(matte(1.0, 1.0, 1.0))
        .build();
    let shot = require_gpu!(scene.shoot("sky_energy", &config(), 1));
    let sky = luma(shot.color_at(WIDTH / 2, 10));
    let floor = shot.luma(Vec3::ZERO);
    let ratio = floor / sky;
    assert!((0.75..1.25).contains(&ratio), "floor {floor} vs sky {sky}");
}

#[test]
fn sky_intensity_changes_the_background() {
    let shoot = |name: &str, intensity: f32| {
        let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 8.0), Vec3::ZERO);
        let sky = Skybox::procedural().with_intensity(intensity);
        scene.doc.spawn("Sky").component("Skybox", &sky).build();
        scene.shoot(name, &config(), 1)
    };
    let dim = require_gpu!(shoot("sky_dim", 0.2));
    let bright = require_gpu!(shoot("sky_bright", 1.0));
    let (dim, bright) = (dim.color_at(WIDTH / 2, 10), bright.color_at(WIDTH / 2, 10));
    assert!(bright.z > bright.x, "sky is not blue: {bright}");
    assert!(
        luma(bright) > luma(dim) + 0.1,
        "intensity has no effect: {dim} vs {bright}"
    );
}

#[test]
fn fog_hides_distant_objects() {
    let shoot = |name: &str, mode: Option<FogMode>| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 8.0), Vec3::ZERO);
        scene.sun(sun_light());
        scene.cube(
            Vec3::new(0.0, 0.0, -20.0),
            Vec3::splat(6.0),
            matte(0.0, 0.0, 0.0),
        );
        if let Some(mode) = mode {
            let fog = FogSettings {
                enabled: true,
                mode,
                color: [1.0, 0.0, 0.0],
                density: 0.1,
                start: 5.0,
                end: 30.0,
                ..Default::default()
            };
            scene
                .doc
                .spawn("Fog")
                .component("FogSettings", &fog)
                .build();
        }
        scene.shoot(name, &config(), 1)
    };
    let clear = require_gpu!(shoot("fog_off", None));
    let modes = [
        FogMode::Linear,
        FogMode::Exponential,
        FogMode::ExponentialSquared,
    ];
    for mode in modes {
        let foggy = require_gpu!(shoot(&format!("fog_{mode:?}"), Some(mode)));
        let far = Vec3::new(0.0, 1.0, -17.0);
        let near = Vec3::new(0.0, 0.0, 5.0);
        let far_change = foggy.color(far).x - clear.color(far).x;
        let near_change = foggy.color(near).x - clear.color(near).x;
        assert!(
            far_change > 0.2,
            "{mode:?} fog is missing far away: {far_change}"
        );
        assert!(
            far_change > near_change + 0.1,
            "{mode:?} fog ignores distance"
        );
    }
}
