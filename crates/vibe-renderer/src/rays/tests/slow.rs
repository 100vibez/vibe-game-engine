//! A GPU that is slow is not a GPU without ray queries (issue #1334).

use super::*;
use wgpu::{PollError, PollStatus, PollType};

/// A device that does its work, but in no time that a wait would give it: a wait with a
/// limit of time ends at the limit, as on a software driver whose cores are busy.
fn slow(device: &wgpu::Device, wait: PollType) -> Result<PollStatus, PollError> {
    match wait {
        PollType::Wait {
            timeout: Some(_), ..
        } => Err(PollError::Timeout),
        wait => device.poll(wait),
    }
}

/// Criterion 4: the check at the start finds its triangle on a device that is slow. The
/// time that the device takes does not make the check say that it has no ray queries.
#[test]
fn req_rnd_027_a_slow_device_passes_the_check_at_the_start() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let check = hardware::check_with(&device.device, &device.queue, &slow);
    pollster::block_on(check).expect("the ray queries of a slow device");
}

/// The first build of the structures of a scene waits for a device that is slow.
#[test]
fn req_rnd_027_a_slow_device_builds_the_structures_of_a_scene() {
    let Some(device) = device(RayPreference::Auto) else {
        return;
    };
    let encoder = device.device.create_command_encoder(&Default::default());
    let submission = device.queue.submit([encoder.finish()]);
    let submission = submission.expect("a submission");
    wait::until_built(&device.device, submission, &slow).expect("the build of a slow device");
}
