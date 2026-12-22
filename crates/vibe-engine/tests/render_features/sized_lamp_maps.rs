//! REQ-RND-091: the lamp map sees close geometry without shadowing its own bulb.

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, LampShadows, Mesh, PointLight, PrimitiveType, RenderConfig, SpotLight,
};
use vibe_engine::scene::SceneBuilderExt;

const LAMP: Vec3 = Vec3::new(0.0, 0.5, 0.0);

fn configuration() -> RenderConfig {
    let mut config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.0);
    config
}

fn scene() -> TestScene {
    // The camera is below the holder and looks down, so only its shadow is in the image.
    TestScene::with_floor(Vec3::new(0.0, 0.23, 0.12), Vec3::ZERO)
}

fn add_lamp(
    renderer: &mut HeadlessRenderer,
    spot: bool,
    radius: f32,
    position: Vec3,
    range: f32,
    intensity: f32,
) -> vibe_engine::ecs::Entity {
    let world = renderer.world_mut();
    world.insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let transform = Transform::from_position(position);
    if spot {
        world.spawn((
            transform,
            SpotLight::new(Vec3::NEG_Y, Vec3::ONE, range, 0.7)
                .with_intensity(intensity)
                .with_shadows(true)
                .with_radius(radius),
        ))
    } else {
        world.spawn((
            transform,
            PointLight::new(Vec3::ONE, range)
                .with_intensity(intensity)
                .with_shadows(true)
                .with_radius(radius),
        ))
    }
}

fn cube(renderer: &mut HeadlessRenderer, position: Vec3, size: Vec3) -> vibe_engine::ecs::Entity {
    renderer.world_mut().spawn((
        Transform::from_position(position).with_scale(size),
        Mesh::cube(),
        matte(0.3, 0.3, 0.3),
    ))
}

#[test]
fn req_rnd_091_point_and_spot_see_close_blockers() {
    let scene = scene();
    for spot in [false, true] {
        let mut renderer = require_gpu!(scene.renderer(&configuration()));
        let lamp = add_lamp(&mut renderer, spot, 0.00025, LAMP, 6.0, 3.5);
        let open = scene.shoot_with(&mut renderer, &format!("sized_map_{spot}_open"), 1);
        assert!(open.luma(Vec3::ZERO) > 0.2);
        for distance in [0.001, 0.003, 0.01, 0.03] {
            let blocker = cube(
                &mut renderer,
                LAMP - Vec3::Y * distance,
                Vec3::new(0.4, 0.1, 0.4) * distance,
            );
            let covered =
                scene.shoot_with(&mut renderer, &format!("sized_map_{spot}_{distance}"), 1);
            assert!(
                covered.luma(Vec3::ZERO) < 0.02,
                "spot {spot}, distance {distance}: {}",
                covered.luma(Vec3::ZERO)
            );
            let lit = Vec3::X * 0.17;
            assert!((covered.luma(lit) - open.luma(lit)).abs() < 0.02);
            renderer.world_mut().despawn(blocker);
        }
        if spot {
            renderer
                .world_mut()
                .get_mut::<SpotLight>(lamp)
                .expect("spot")
                .radius = 0.0;
        } else {
            renderer
                .world_mut()
                .get_mut::<PointLight>(lamp)
                .expect("point")
                .radius = 0.0;
        }
        cube(
            &mut renderer,
            LAMP - Vec3::Y * 0.01,
            Vec3::new(0.004, 0.001, 0.004),
        );
        let legacy = scene.shoot_with(&mut renderer, &format!("sized_map_{spot}_legacy"), 1);
        assert!(
            open.image == legacy.image,
            "the unsized lamp still clips the close blocker ({} changed pixels)",
            open.changed_pixels(&legacy)
        );
    }
}

#[test]
fn req_rnd_091_bulb_does_not_shadow_the_floor() {
    let scene = scene();
    for spot in [false, true] {
        for (radius, bulb_radius) in [(0.02, 0.02), (0.0, 0.03)] {
            let mut renderer = require_gpu!(scene.renderer(&configuration()));
            check_bulb(&scene, &mut renderer, LAMP, spot, radius, bulb_radius);
        }
    }
}

#[test]
fn req_rnd_091_bulb_does_not_shadow_the_floor_far_from_origin() {
    let origin = Vec3::new(1000.0, 0.0, -1000.0);
    // Look at the floor beyond the edge of the downward cube face, where the
    // shadow projection subtracts world coordinates of large magnitude.
    let target = origin + Vec3::X * 0.65;
    let mut scene = TestScene::new(target + Vec3::new(0.0, 0.23, 0.12), target);
    scene
        .doc
        .spawn_plane()
        .position_vec(origin)
        .scale(60.0, 1.0, 60.0)
        .material(matte(0.5, 0.5, 0.5))
        .build();
    for spot in [false, true] {
        let mut renderer = require_gpu!(scene.renderer(&configuration()));
        check_bulb(&scene, &mut renderer, origin + LAMP, spot, 0.025, 0.025);
    }
}

fn check_bulb(
    scene: &TestScene,
    renderer: &mut HeadlessRenderer,
    place: Vec3,
    spot: bool,
    radius: f32,
    bulb_radius: f32,
) {
    let lamp = add_lamp(renderer, spot, radius, place, 6.0, 3.5);
    if spot {
        renderer
            .world_mut()
            .get_mut::<SpotLight>(lamp)
            .expect("spot")
            .direction = (scene.target - place).normalize();
    }
    let name = format!("bulb_{spot}_{radius}_{}", place.x);
    let bare = scene.shoot_with(renderer, &format!("{name}_bare"), 1);
    assert!(bare.luma(scene.target) > 0.2);
    for tessellation in [6, 48] {
        let bulb = renderer.world_mut().spawn((
            Transform::from_position(place).with_scale(Vec3::splat(2.0 * bulb_radius)),
            Mesh::primitive(PrimitiveType::Sphere {
                subdivisions: tessellation,
            }),
            matte(0.5, 0.5, 0.5),
        ));
        let with_bulb = scene.shoot_with(renderer, &format!("{name}_{tessellation}"), 1);
        assert!(bare.image == with_bulb.image,
            "spot {spot}, radius {radius}, position {place}, tessellation {tessellation}: {} changed pixels",
            bare.changed_pixels(&with_bulb));
        renderer.world_mut().despawn(bulb);
    }
}

#[test]
fn req_rnd_091_small_hole_in_a_close_lid_projects_a_spot() {
    let scene = scene();
    let mut renderer = require_gpu!(scene.renderer(&configuration()));
    add_lamp(&mut renderer, false, 0.00025, LAMP, 6.0, 3.5);
    let hole = 0.00075;
    // A square hole in four opaque plates, 3 cm below the emitter (inside the old near plane).
    let width = 0.04;
    for axis in [Vec3::X, Vec3::Z] {
        let side = Vec3::new(axis.z, 0.0, axis.x);
        for sign in [-1.0, 1.0] {
            let center = LAMP - Vec3::Y * 0.03 + axis * sign * (width + hole) * 0.5;
            cube(
                &mut renderer,
                center,
                axis * width + side * (2.0 * width + hole) + Vec3::Y * 0.0002,
            );
        }
    }
    let shot = scene.shoot_with(&mut renderer, "sized_map_small_hole", 1);
    assert!(
        shot.luma(Vec3::ZERO) > 0.15,
        "small hole closed: {}",
        shot.luma(Vec3::ZERO)
    );
    assert!(
        shot.luma(Vec3::X * 0.025) < 0.02,
        "lid leaks: {}",
        shot.luma(Vec3::X * 0.025)
    );
}

#[test]
fn req_rnd_091_far_shadow_remains_and_grazing_floor_stays_lit() {
    let scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 8.0), Vec3::ZERO);
    let mut renderer = require_gpu!(scene.renderer(&configuration()));
    let position = Vec3::new(0.0, 110.0, 0.0);
    let lamp = add_lamp(&mut renderer, false, 0.00025, position, 115.0, 1.0e8);
    let blocker = cube(&mut renderer, position * 0.5, Vec3::new(2.0, 1.0, 2.0));
    let shot = scene.shoot_with(&mut renderer, "sized_map_far", 1);
    assert!(shot.luma(Vec3::ZERO) < 0.02);
    assert!(shot.luma(Vec3::X * 4.0) > 0.2);
    renderer.world_mut().despawn(blocker);
    // At a grazing angle the receiver's distance spans many depth values in each texel.
    renderer
        .world_mut()
        .get_mut::<Transform>(lamp)
        .expect("lamp")
        .position = Vec3::new(0.0, 1.0, -100.0);
    let grazing = scene.shoot_with(&mut renderer, "sized_map_grazing", 1);
    renderer
        .world_mut()
        .get_mut::<PointLight>(lamp)
        .expect("lamp")
        .cast_shadows = false;
    let no_shadows = scene.shoot_with(&mut renderer, "sized_map_grazing_unshadowed", 1);
    assert!(no_shadows.luma(Vec3::ZERO) > 0.2);
    assert!(
        grazing.difference(&no_shadows) < 0.005,
        "grazing floor self-shadows"
    );
}
