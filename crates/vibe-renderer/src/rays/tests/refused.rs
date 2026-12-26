//! A recording that the queue refused leaves no ray structure behind that later frames trust
//! (REQ-RND-107, criterion 4).

use std::sync::Arc;

use super::*;
use crate::graph::GraphSubmission;
use crate::work::CountedDevice;

/// Records the use of a buffer that is destroyed before the recording is submitted, so that
/// the queue refuses the recording and the device lives on.
fn spoil(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
    let buffer = |usage| {
        device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Destroyed before the recording is submitted"),
            size: 8,
            usage,
            mapped_at_creation: false,
        })
    };
    let from = buffer(wgpu::BufferUsages::COPY_SRC);
    let to = buffer(wgpu::BufferUsages::COPY_DST);
    encoder.copy_buffer_to_buffer(&from, 0, &to, 0, 8);
    from.destroy();
}

/// Records the places `transforms` of the instances in a recording of the graph that the
/// queue refuses. The error of the library is caught, as by a program that goes on after it.
fn refused_frame(device: &RayDevice, scene: &mut RayScene, transforms: &[Mat4]) {
    let masks: Vec<u8> = scene.instance_masks().collect();
    let recording = Arc::new(GraphSubmission::default());
    let scope = device
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let mut encoder = device.device.create_command_encoder(&Default::default());
    let commands = (&mut encoder, Some(&recording));
    scene
        .update_in(&device.device, commands, transforms, &masks)
        .expect("the places are recorded");
    spoil(&device.device, &mut encoder);
    let taken = device.queue.submit([encoder.finish()]);
    recording.finish(Some(taken.is_some()));
    assert!(taken.is_none(), "the queue refused the recording");
    let error = pollster::block_on(scope.pop());
    assert!(error.is_some(), "the library names the cause");
}

/// Records the places `transforms` and the rays in the next recording of the graph, which
/// the queue takes, and gives what the rays hit.
fn frame(device: &RayDevice, scene: &mut RayScene, transforms: &[Mat4], rays: &[Ray]) -> Vec<Hit> {
    let masks: Vec<u8> = scene.instance_masks().collect();
    let recording = Arc::new(GraphSubmission::default());
    let mut encoder = device.device.create_command_encoder(&Default::default());
    let commands = (&mut encoder, Some(&recording));
    scene
        .update_in(&device.device, commands, transforms, &masks)
        .expect("the places are recorded");
    let buffer = readback::encode(&device.device, &mut encoder, scene, rays, Query::Nearest)
        .expect("the rays are recorded");
    let taken = device.queue.submit([encoder.finish()]);
    recording.finish(Some(taken.is_some()));
    let submission = taken.expect("the queue takes the recording");
    readback::read(&device.device, &buffer, submission).expect("the hits are read")
}

/// The first ray hits the quad where it was made, the second where it moves to.
fn rays() -> [Ray; 2] {
    [
        Ray::new(Vec3::new(0.1, 0.2, 0.0), Vec3::Z, 0., 10.),
        Ray::new(Vec3::new(3.1, 0.2, 0.0), Vec3::Z, 0., 10.),
    ]
}

fn check_moved(hits: &[Hit], frame: &str) {
    assert!(
        !hits[0].found(),
        "{frame}: nothing is left at the old place"
    );
    assert!(hits[1].found(), "{frame}: the quad is at its new place");
    assert!((hits[1].distance - 4.0).abs() < 1e-5, "{frame}");
}

// REQ-RND-107, criterion 4. Before the repair the scene called the structure of the moved
// instance built when its build was recorded, the next frame recorded no build, and its rays
// were sent into a structure that no GPU had built: the library refused that frame as well.
#[test]
fn req_rnd_107_a_moved_ray_scene_is_built_again_after_a_refused_recording() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let material = Material::default();
    let instance = RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.0));
    let mut scene = RayScene::new(
        &device,
        &[quad()],
        &[RayMaterial::new(&material, None)],
        &[instance],
    )
    .expect("scene");
    let (still, moved) = (
        [Mat4::from_translation(Vec3::Z * 2.0)],
        [Mat4::from_translation(Vec3::new(3., 0., 4.))],
    );
    let rays = rays();
    let hits = frame(&device, &mut scene, &still, &rays);
    assert!(hits[0].found() && !hits[1].found(), "the scene as made");

    // The instance moves in a frame that the queue refuses, and stays there.
    refused_frame(&device, &mut scene, &moved);
    check_moved(&frame(&device, &mut scene, &moved, &rays), "after one");
    check_moved(&frame(&device, &mut scene, &moved, &rays), "the next");

    // Several refused frames in a row, in which nothing moves any more.
    let back = [Mat4::from_translation(Vec3::new(3., 0., 4.))];
    for _ in 0..3 {
        refused_frame(&device, &mut scene, &back);
    }
    check_moved(&frame(&device, &mut scene, &back, &rays), "after three");
}
