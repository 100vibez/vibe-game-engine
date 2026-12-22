//! Precision at distant and grazing raster receivers, also away from the world origin.
use glam::{Quat, Vec3};
use vibe_core::Transform;
use vibe_renderer::rays::{RayPreference, RayShadowDenoiser};
use vibe_renderer::Camera;

use super::Harness;

#[test]
fn req_rnd_027_sized_lamp_bias_keeps_far_unblocked_receivers_lit() {
    let Some(mut h) = Harness::new(
        (96, 96),
        RayPreference::Hardware,
        RayShadowDenoiser::Adaptive,
    ) else {
        return;
    };
    let camera = h
        .world
        .spawn((Transform::default(), Camera::perspective(28.0, 0.1, 150.0)));
    let wall = h.cube(Vec3::NEG_Z * 10.0, Vec3::new(100.0, 100.0, 0.1));
    let light = h.light(Vec3::ZERO, 0.0005);
    for origin in [Vec3::ZERO, Vec3::splat(200.0)] {
        h.world
            .get_mut::<Transform>(camera)
            .expect("camera")
            .position = origin;
        h.world.get_mut::<Transform>(light).expect("light").position = origin + Vec3::X;
        for depth in [10.0, 20.0, 30.0] {
            for angle in [0.0_f32, 70.0] {
                let mut transform = h.world.get_mut::<Transform>(wall).expect("receiver");
                transform.position = origin - Vec3::Z * depth;
                transform.rotation = Quat::from_rotation_y(angle.to_radians());
                drop(transform);
                // A frame gap invalidates history, exposing the current receiver bias.
                h.state.next_frame();
                h.draw();
                let vis = h.visibility().expect("receiver visibility");
                let center = vis
                    .as_chunks::<96>()
                    .0
                    .iter()
                    .skip(36)
                    .take(24)
                    .flat_map(|row| row[36..60].iter());
                let minimum = center.copied().fold(1.0, f32::min);
                assert!(
                    minimum > 0.99,
                    "self shadow at {origin}, {depth} m, {angle} degrees: {minimum}"
                );
            }
        }
    }
}
