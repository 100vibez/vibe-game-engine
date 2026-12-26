//! Looks around the camera for surfaces, with rays on the GPU, and reads back what they found
//! (ADR-0191).
//!
//! The answer is read a fixed number of frames after the question, so that the same scene gets the
//! same probes in the same frames each time.

use std::sync::{Arc, OnceLock};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::{Buffer, BufferUsages, CommandEncoder, ComputePipeline, Device, Queue};

use super::bindings::{compute_with, entries};
use super::scene::TracedScene;
use crate::gi::surfaces::{Surface, LOOK_RAYS, MOST_AIMS};
use crate::pass::KeptBindGroups;
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

/// Frames from a question to its answer, as in `report.rs`.
const FRAMES: u32 = 4;
/// What the rays find: the place, the normal or [`NOTHING`], the width of the room, what the place
/// sees of a cell, and two numbers without a use.
type Found = [u32; 8];
/// As `NOTHING` in `probe_look.wgsl`.
const NOTHING: u32 = 0x8000_8000;
const SIZE: u64 = LOOK_RAYS as u64 * size_of::<Found>() as u64;

/// `Look` of the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LookUniform {
    eye: [f32; 3],
    rays: u32,
    turn: [f32; 3],
    /// Cells in the list of those that rays are aimed into.
    aims: u32,
}

/// A look whose answer is on its way.
struct Asked {
    eye: Vec3,
    frames: u32,
    /// Whether the answer can be read, once that is known. `None` in the frame of the question,
    /// whose copy the GPU does not have yet.
    ready: Option<Arc<OnceLock<bool>>>,
}

/// The pass that looks around, and its answer.
pub(super) struct LookAround {
    pipeline: ComputePipeline,
    look: Buffer,
    aims: Buffer,
    found: Buffer,
    answer: Buffer,
    asked: Option<Asked>,
}

impl LookAround {
    pub fn new(device: &Device) -> Self {
        let module = crate::shader::create_shader_module(device, &source(), "Look Around");
        let buffer = |label, size, usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let look = size_of::<LookUniform>() as u64;
        let read = BufferUsages::COPY_DST | BufferUsages::MAP_READ;
        let write = BufferUsages::STORAGE | BufferUsages::COPY_SRC;
        Self {
            pipeline: compute_with(device, &module, "main", None),
            look: buffer(
                "Look Around",
                look,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            aims: buffer(
                "Cells to Look Into",
                (MOST_AIMS * size_of::<[f32; 4]>()) as u64,
                BufferUsages::STORAGE | BufferUsages::COPY_DST,
            ),
            found: buffer("Surfaces Around", SIZE, write),
            answer: buffer("Surfaces Around, Read", SIZE, read),
            asked: None,
        }
    }

    /// Whether a look can begin.
    pub fn is_free(&self) -> bool {
        self.asked.is_none()
    }

    /// Forgets the look that is on its way, as when its scene is gone.
    pub fn forget(&mut self) {
        if self.asked.take().is_some_and(|asked| asked.ready.is_some()) {
            self.answer.unmap();
        }
    }

    /// Looks around from `eye`. `number` is that of the look: each has other directions.
    /// Half of the rays go into the cells of `aims`, if there are any.
    pub fn ask(
        &mut self,
        groups: &mut KeptBindGroups,
        (queue, encoder): (&Queue, &mut CommandEncoder),
        scene: &TracedScene,
        (eye, number, aims): (Vec3, u32, &[[f32; 4]]),
    ) {
        let look = LookUniform {
            eye: eye.to_array(),
            rays: LOOK_RAYS,
            turn: [
                part(number, 3_242_174_889),
                part(number, 2_447_445_414),
                0.0,
            ],
            aims: aims.len() as u32,
        };
        if !aims.is_empty() {
            queue.upload_buffer(&self.aims, 0, bytemuck::cast_slice(aims));
        }
        queue.upload_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        let group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Look Around"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries([
                self.look.as_entire_binding(),
                scene.boxes(),
                scene.triangles(),
                self.found.as_entire_binding(),
                self.aims.as_entire_binding(),
            ]),
        });
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Look Around"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(LOOK_RAYS.div_ceil(64), 1, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&self.found, 0, &self.answer, 0, SIZE);
        self.asked = Some(Asked {
            eye,
            frames: 0,
            ready: None,
        });
    }

    /// Goes on by a frame. Returns from where a look was, and the surfaces that it
    /// found, in the frame in which they are read.
    pub fn next_frame(&mut self, device: &Device) -> Option<(Vec3, Vec<Surface>)> {
        let answer = &self.answer;
        let asked = self.asked.as_mut()?;
        asked.frames += 1;
        let ready = asked.ready.get_or_insert_with(|| map(answer));
        if asked.frames < FRAMES {
            return None;
        }
        if ready.get().is_none() {
            // In a browser there is no waiting, and the answer comes in a later frame.
            if let Err(error) = device.poll(wgpu::PollType::wait_indefinitely()) {
                log::warn!("The surfaces around the camera are not known: {error}");
            }
        }
        let can_be_read = *ready.get()?;
        let eye = asked.eye;
        let mut found = Vec::new();
        if can_be_read {
            if let Ok(bytes) = self.answer.slice(..).get_mapped_range() {
                let places: &[Found] = bytemuck::cast_slice(&bytes);
                found.extend(places.iter().filter_map(surface));
            }
        }
        self.forget();
        Some((eye, found))
    }
}

fn map(answer: &Buffer) -> Arc<OnceLock<bool>> {
    let ready = Arc::new(OnceLock::new());
    let done = Arc::clone(&ready);
    let read = move |result: Result<(), wgpu::BufferAsyncError>| {
        let _ = done.set(result.is_ok());
    };
    answer.slice(..).map_async(wgpu::MapMode::Read, read);
    ready
}

/// Number `number` of a row that fills the space from 0 to 1 evenly, in steps of `step` 2^-32
/// (Roberts 2018, for two numbers).
fn part(number: u32, step: u32) -> f32 {
    (number.wrapping_mul(step).wrapping_add(1 << 31) >> 8) as f32 / (1 << 24) as f32
}

/// The surface that a ray found.
fn surface(found: &Found) -> Option<Surface> {
    let [x, y, z, normal, width, sight, ..] = *found;
    let place = Vec3::new(f32::from_bits(x), f32::from_bits(y), f32::from_bits(z));
    (normal != NOTHING && place.is_finite()).then(|| Surface {
        place,
        normal: unfolded(normal),
        width: f32::from_bits(width),
        sight: (sight >> 8, sight as u8),
    })
}

/// The direction that `oct_encode` (`octahedral.wgsl`) and `pack2x16snorm` made a number of.
fn unfolded(number: u32) -> Vec3 {
    let part = |bits: u32| f32::from(bits as u16 as i16) / 32767.0;
    let (x, y) = (part(number), part(number >> 16));
    let z = 1.0 - x.abs() - y.abs();
    if z >= 0.0 {
        return Vec3::new(x, y, z).normalize_or_zero();
    }
    let turned = |a: f32, other: f32| (1.0 - other.abs()) * if a >= 0.0 { 1.0 } else { -1.0 };
    Vec3::new(turned(x, y), turned(y, x), z).normalize_or_zero()
}

fn source() -> String {
    [
        shader_file!("probe_look.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("rays/bvh.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

#[cfg(test)]
mod tests;
