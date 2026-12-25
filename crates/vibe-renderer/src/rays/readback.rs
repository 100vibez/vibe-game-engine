//! The small native readback used by the startup check and the focused ray tests.

use super::{wait, Hit, Query, Ray, RayError, RayScene};
use crate::work::CountedDevice;
use wgpu::{Buffer, BufferUsages, CommandEncoder, Device, SubmissionIndex};

pub(super) fn encode(
    device: &Device,
    encoder: &mut CommandEncoder,
    scene: &RayScene,
    rays: &[Ray],
    query: Query,
) -> Result<Buffer, RayError> {
    let input = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Ray check inputs"),
        contents: bytemuck::cast_slice(rays),
        usage: BufferUsages::STORAGE,
    });
    let size = (size_of::<Hit>() * rays.len()) as u64;
    let make = |label, usage| {
        device.make_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let hits = make(
        "Ray check hits",
        BufferUsages::STORAGE | BufferUsages::COPY_SRC,
    );
    let read = make(
        "Ray check readback",
        BufferUsages::MAP_READ | BufferUsages::COPY_DST,
    );
    scene.encode(device, encoder, &input, &hits, rays.len() as u32, query)?;
    encoder.copy_buffer_to_buffer(&hits, 0, &read, 0, size);
    Ok(read)
}

/// The hits in `buffer`, once the GPU has done `submission`. For the tests, which ask the
/// device itself.
#[cfg(test)]
pub(super) fn read(
    device: &Device,
    buffer: &Buffer,
    submission: SubmissionIndex,
) -> Result<Vec<Hit>, RayError> {
    read_with(device, buffer, submission, &wait::of_the_device)
}

/// [`read`], with the way to wait for the device.
pub(super) fn read_with(
    device: &Device,
    buffer: &Buffer,
    submission: SubmissionIndex,
    poll: wait::Poll<'_>,
) -> Result<Vec<Hit>, RayError> {
    let (send, receive) = std::sync::mpsc::channel();
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = send.send(result);
    });
    wait::until_done(device, submission, poll).map_err(|e| RayError::Query(e.to_string()))?;
    // The wait calls the function above when the work is done, so the answer is here.
    receive
        .try_recv()
        .map_err(|e| RayError::Query(format!("the hits were not given for reading: {e}")))?
        .map_err(|e| RayError::Query(e.to_string()))?;
    let view = slice
        .get_mapped_range()
        .map_err(|e| RayError::Query(e.to_string()))?;
    let result = bytemuck::try_cast_slice::<u8, Hit>(&view)
        .map_err(|e| RayError::Query(e.to_string()))?
        .to_vec();
    drop(view);
    buffer.unmap();
    Ok(result)
}
