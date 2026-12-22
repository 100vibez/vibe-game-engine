//! The closed ember's holder is much closer to the source than the lamp maps' near plane.
use std::f32::consts::FRAC_PI_2;

use glam::{Quat, Vec3};
use vibe_assets::{AssetNames, Assets, GltfLoader, Model};
use vibe_core::Transform;
use vibe_renderer::rays::{RayPreference, RayShadowDenoiser};
use vibe_renderer::{AmbientLight, Camera};

use super::Harness;

#[test]
fn req_rnd_027_sized_lamp_sees_the_ember_holder_from_one_millimetre() {
    let Some(mut h) = Harness::new(
        (96, 96),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    ) else {
        return;
    };
    h.world.insert_resource(AmbientLight::new(Vec3::ZERO, 0.0));
    h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -0.1),
        Camera::orthographic(1.0, 0.01, 100.0),
    ));
    h.cube(Vec3::new(0.0, 0.0, -1.05), Vec3::new(2.0, 2.0, 0.1));
    h.light(Vec3::ZERO, 0.00025);
    // Four sides of the holder and its bottom, with the ember inside. The camera is below it.
    for axis in [Vec3::X, Vec3::Y] {
        let scale = if axis == Vec3::X {
            Vec3::new(0.001, 0.04, 0.03)
        } else {
            Vec3::new(0.04, 0.001, 0.03)
        };
        for side in [-1.0, 1.0] {
            h.cube(axis * (side * 0.02) - Vec3::Z * 0.015, scale);
        }
    }
    let bottom = h.cube(Vec3::new(0.0, 0.0, -0.0011), Vec3::new(0.04, 0.04, 0.0002));
    h.warm();
    for depth in [0.001, 0.01, 0.03] {
        h.world
            .get_mut::<Transform>(bottom)
            .expect("holder bottom")
            .position
            .z = -depth - 0.0001;
        h.draw();
        let visibility = h.visibility().expect("holder shadow visibility");
        assert!(
            visibility.iter().all(|&value| value < 0.001),
            "floor receives light through the holder at {depth} m"
        );
        let hdr = h.hdr();
        let max = hdr
            .pixels()
            .flat_map(|pixel| pixel.0[..3].iter().copied())
            .fold(0.0, f32::max);
        assert!(max < 0.001, "the floor is not black at {depth} m: {max}");
    }
}

/// By hand with the actual shadow mesh, kept outside the repository. Its ember marker is
/// (0, -0.023_819, 0), in metres with Y up.
#[test]
#[ignore = "needs the external bowl shadow GLB and writes its pictures"]
fn measure_req_rnd_027_real_bowl_shadow() {
    let Some(mut h) = Harness::new(
        (768, 768),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    ) else {
        panic!("real bowl test needs ray queries");
    };
    h.world.insert_resource(AmbientLight::new(Vec3::ZERO, 0.0));
    load_bowl(&mut h);
    let camera = h.world.spawn((
        Transform::from_xyz(0.0, -0.12, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        Camera::orthographic(1.0, 0.01, 100.0),
    ));
    let floor = h.cube(Vec3::new(0.0, -1.05, 0.0), Vec3::new(2.0, 0.1, 2.0));
    h.draw();
    h.state.wait_for_copies();
    h.warm();
    let visibility = h.visibility().expect("bowl floor visibility");
    let max = visibility.iter().copied().fold(0.0, f32::max);
    println!("BOWL floor max visibility {max}");
    let directory = super::compare::directory();
    super::compare::picture(&directory.join("real-bowl-floor.png"), &visibility, h.size);
    super::compare::light_picture(&h, &directory.join("real-bowl-floor-lit.png"));
    assert!(max < 0.001, "light leaks through the real bowl bottom");
    capture_ceiling(&mut h, camera, floor, &directory);
}

fn load_bowl(h: &mut Harness) {
    let path = std::env::var_os("VIBE_RAY_BOWL_MODEL").expect("external bowl GLB path");
    let model = GltfLoader::load_from_file(path).expect("bowl GLB");
    let name = "bowl-shadow.glb";
    let mut names = AssetNames::default();
    let id = names.handle::<Model>(name).id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, model);
    h.world.insert_resource(names);
    h.world.insert_resource(models);
    h.world
        .spawn((Transform::default(), vibe_renderer::Mesh::asset(name)));
    h.light(Vec3::new(0.0, -0.023_819, 0.0), 0.00025);
}

fn capture_ceiling(
    h: &mut Harness,
    camera: vibe_core::ecs::Entity,
    floor: vibe_core::ecs::Entity,
    directory: &std::path::Path,
) {
    let mut receiver = h
        .world
        .get_mut::<Transform>(floor)
        .expect("ceiling receiver");
    receiver.position.y = 3.05;
    receiver.scale.x = 4.0;
    receiver.scale.z = 4.0;
    drop(receiver);
    let mut transform = h
        .world
        .get_mut::<Transform>(camera)
        .expect("camera above lid");
    transform.position.y = 0.15;
    transform.rotation = Quat::from_rotation_x(FRAC_PI_2);
    drop(transform);
    h.world
        .get_mut::<Camera>(camera)
        .expect("camera projection")
        .projection = Camera::orthographic(3.0, 0.01, 100.0).projection;
    h.warm();
    let visibility = h.visibility().expect("bowl ceiling visibility");
    super::compare::picture(
        &directory.join("real-bowl-ceiling.png"),
        &visibility,
        h.size,
    );
    super::compare::light_picture(h, &directory.join("real-bowl-ceiling-lit.png"));
    println!(
        "BOWL ceiling visible: {} pixels with visibility above 0.5",
        visibility.iter().filter(|&&value| value > 0.5).count()
    );
}

#[test]
fn req_rnd_027_opaque_ember_outside_the_emitter_blocks_the_light() {
    let Some(mut h) = Harness::new(
        (96, 96),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    ) else {
        return;
    };
    use vibe_renderer::{Material, Mesh, PrimitiveType};
    h.world.insert_resource(AmbientLight::new(Vec3::ZERO, 0.0));
    h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -0.1),
        Camera::orthographic(1.0, 0.01, 100.0),
    ));
    h.cube(Vec3::new(0.0, 0.0, -1.05), Vec3::new(2.0, 2.0, 0.1));
    let radius = 0.02;
    h.light(Vec3::ZERO, radius);
    let ember = h.world.spawn((
        Transform::default().with_scale(Vec3::splat(1.9 * radius)),
        Mesh::primitive(PrimitiveType::Sphere { subdivisions: 32 }),
        Material::default(),
    ));
    h.warm();
    assert!(h
        .visibility()
        .expect("inner ember")
        .iter()
        .all(|&value| value > 0.99));
    h.world
        .get_mut::<Transform>(ember)
        .expect("ember grows")
        .scale = Vec3::splat(2.2 * radius);
    h.warm();
    assert!(h
        .visibility()
        .expect("outer ember")
        .iter()
        .all(|&value| value < 0.01));
}
