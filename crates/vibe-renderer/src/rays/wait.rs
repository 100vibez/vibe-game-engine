//! Waits for the GPU, in the check at the start and where the structures of a scene are built.
//!
//! The time that the GPU takes does not end a wait (ADR-0170, amendment of 2026-12-25). A
//! software driver that shares its cores with other work needs many seconds for its first
//! ray query, and a wait that gave up after ten said that the device has no ray queries
//! (issue #1334). A wait ends when the work is done. A device that its driver reports as
//! lost ends it too, as it ends every other wait of the renderer: `wgpu` stops the program
//! with the error of the device.

use wgpu::{Device, PollError, PollStatus, PollType, SubmissionIndex};

use super::RayError;

/// How a wait asks the device: [`of_the_device`], or in a test a device that is slow.
pub(super) type Poll<'a> = &'a dyn Fn(&Device, PollType) -> Result<PollStatus, PollError>;

/// Asks the device itself.
pub(super) fn of_the_device(device: &Device, wait: PollType) -> Result<PollStatus, PollError> {
    device.poll(wait)
}

/// Waits until the GPU has done the work of `submission`, however long that takes.
pub(super) fn until_done(
    device: &Device,
    submission: SubmissionIndex,
    poll: Poll<'_>,
) -> Result<(), PollError> {
    let wait = PollType::Wait {
        submission_index: Some(submission),
        timeout: None,
    };
    poll(device, wait).map(|_| ())
}

/// Waits until the first build of the structures of a scene is done.
pub(super) fn until_built(
    device: &Device,
    submission: SubmissionIndex,
    poll: Poll<'_>,
) -> Result<(), RayError> {
    until_done(device, submission, poll)
        .map_err(|error| RayError::Hardware(format!("initial build: {error}")))
}
