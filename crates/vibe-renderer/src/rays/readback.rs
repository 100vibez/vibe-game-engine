//! The small native readback used by the startup check and the focused ray tests.

use super::{Hit, Query, Ray, RayError, RayScene};
use crate::work::CountedDevice;
use std::time::Duration;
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

pub(super) fn read(
    device: &Device,
    buffer: &Buffer,
    submission: SubmissionIndex,
) -> Result<Vec<Hit>, RayError> {
    let (send, receive) = std::sync::mpsc::channel();
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = send.send(result);
    });
    let timeout = Duration::from_secs(10);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .map_err(|e| RayError::Query(e.to_string()))?;
    receive
        .recv_timeout(timeout)
        .map_err(|e| RayError::Query(e.to_string()))?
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
