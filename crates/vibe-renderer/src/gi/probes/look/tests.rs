use super::*;
use crate::gi::{Bvh, GlowTree, TraceTriangle};

/// The scene of a floor of 20 m around the origin.
fn floor(device: &Device) -> Option<TracedScene> {
    let at = |x: f32, z: f32| Vec3::new(10.0 * x, 0.0, 10.0 * z);
    let corners = [
        [at(-1.0, -1.0), at(-1.0, 1.0), at(1.0, -1.0)],
        [at(1.0, 1.0), at(1.0, -1.0), at(-1.0, 1.0)],
    ];
    let mut triangles = corners.map(|corners| TraceTriangle::new(corners, Vec3::ONE, Vec3::ZERO));
    let glow = GlowTree::new(&mut triangles);
    TracedScene::new(device, &Bvh::new(triangles.to_vec()), glow)
}

#[test]
fn a_look_finds_the_places_and_normals_of_a_floor_after_four_frames() {
    let Some(context) = crate::pass::test_context() else {
        return;
    };
    let (device, queue) = (&context.device, &context.queue);
    let scene = floor(device).expect("a floor");
    let mut look = LookAround::new(device);
    let mut groups = KeptBindGroups::new(device);
    let eye = Vec3::new(0.0, 2.0, 0.0);
    let mut before = Vec::new();
    for number in 0..2 {
        assert!(look.is_free());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let encoding = (queue, &mut encoder);
        look.ask(&mut groups, encoding, &scene, (eye, number, &[]));
        queue.submit([encoder.finish()]);
        for _ in 1..FRAMES {
            assert!(look.next_frame(device).is_none());
        }
        let (from, found) = look.next_frame(device).expect("an answer");
        assert_eq!(from, eye);
        // The floor fills 0.44 of what is below the eye, by its angle.
        assert!(found.len() > 5000, "{} found", found.len());
        for Surface {
            place,
            normal,
            width,
            ..
        } in &found
        {
            assert!(*width > 1e19, "{width} under the open sky");
            assert!(place.y.abs() < 1e-3 && place.x.abs() < 10.01 && place.z.abs() < 10.01);
            assert!(normal.distance(Vec3::Y) < 1e-3, "{normal}");
        }
        assert_ne!(before, found, "the same rays twice");
        before = found;
    }
}

#[test]
fn every_second_ray_goes_into_the_cells_that_it_is_aimed_at() {
    let Some(context) = crate::pass::test_context() else {
        return;
    };
    let (device, queue) = (&context.device, &context.queue);
    let scene = floor(device).expect("a floor");
    let mut look = LookAround::new(device);
    let mut groups = KeptBindGroups::new(device);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let encoding = (queue, &mut encoder);
    let eye = Vec3::new(-9.0, 1.0, 0.0);
    // The cell reaches half a metre into the floor, 15 m away.
    let aims = [[6.0, -0.5, 0.0, 1.0]];
    look.ask(&mut groups, encoding, &scene, (eye, 0, &aims));
    queue.submit([encoder.finish()]);
    let answer = (0..FRAMES).find_map(|_| look.next_frame(device));
    let (_, found) = answer.expect("an answer");
    let near = |surface: &&Surface| surface.place.distance(Vec3::new(6.5, 0.0, 0.5)) < 10.0;
    let part = found.iter().filter(near).count() as f32 / f32::from(LOOK_RAYS as u16);
    assert!(part > 0.2, "{part} of the rays came near the cell");
}

#[test]
fn a_normal_comes_back_as_it_was_packed() {
    let snorm = |a: f32| (a * 32767.0).round() as i16 as u16 as u32;
    for (normal, x, y) in [
        (Vec3::Z, 0.0, 0.0),
        (Vec3::X, 1.0, 0.0),
        (-Vec3::Y, 0.0, -1.0),
        (-Vec3::Z, 1.0, 1.0),
        (-Vec3::Z, -1.0, -1.0),
    ] {
        assert!(unfolded(snorm(x) | snorm(y) << 16).distance(normal) < 1e-3);
    }
}
