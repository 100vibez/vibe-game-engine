//! Buffers of the current samples, spatial work and previous samples.
use std::sync::Arc;

use wgpu::{Buffer, BufferUsages, Device, Queue};

use crate::pass::NodeError;
use crate::work::{CountedDevice, CountedQueue};

use super::Frame;

pub(super) struct Targets {
    pub size: (u32, u32),
    pub frame: Buffer,
    pub raw: Buffer,
    pub horizontal: Buffer,
    pub previous_models: Buffer,
    pub history: [Buffer; 2],
    pub visibility: Arc<Buffer>,
}

impl Targets {
    pub fn new(device: &Device, size: (u32, u32)) -> Result<Self, NodeError> {
        let pixels = u64::from(size.0) * u64::from(size.1);
        // ShadowSample has four words in WGSL. Keep all buffers below the binding limit.
        let sample_bytes = pixels
            .checked_mul(16)
            .filter(|bytes| {
                *bytes > 0
                    && *bytes <= u64::from(device.limits().max_storage_buffer_binding_size)
                    && *bytes <= device.limits().max_buffer_size
            })
            .ok_or_else(|| {
                NodeError::InvalidConfiguration(
                    "ray shadow resolution exceeds storage limit".into(),
                )
            })?;
        let buffer = |label, size, usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let samples = |label| buffer(label, sample_bytes, BufferUsages::STORAGE);
        Ok(Self {
            size,
            frame: buffer(
                "Ray shadow frame",
                size_of::<Frame>() as u64,
                BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            ),
            raw: samples("Ray shadow samples"),
            horizontal: samples("Horizontal ray shadows"),
            previous_models: buffer(
                "Previous ray transforms",
                64,
                BufferUsages::STORAGE | BufferUsages::COPY_DST,
            ),
            history: [
                samples("Ray shadow history A"),
                samples("Ray shadow history B"),
            ],
            visibility: Arc::new(buffer(
                "Sized-lamp visibility",
                (pixels + 4) * 4,
                BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
            )),
        })
    }

    pub fn update_previous_models(
        &mut self,
        device: &Device,
        queue: &Queue,
        (current, previous): (&[glam::Mat4], &[glam::Mat4]),
    ) {
        let size = std::mem::size_of_val(previous) as u64;
        if size == 0 {
            return;
        }
        if self.previous_models.size() < size {
            self.previous_models = device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Previous ray transforms"),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        let matrices: Vec<_> = current
            .iter()
            .zip(previous)
            .map(|(&now, &old)| previous_model(now, old).to_cols_array_2d())
            .collect();
        queue.upload_buffer(&self.previous_models, 0, bytemuck::cast_slice(&matrices));
    }

    pub fn swap_history(&mut self) {
        self.history.swap(0, 1);
    }
}

// An instance that was masked for an invalid raster transform has no previous hit position.
// A recovered instance gets its current matrix, with zero estimated blocker motion.
fn previous_model(now: glam::Mat4, old: glam::Mat4) -> glam::Mat4 {
    let valid = |m: glam::Mat4| m.is_finite() && m.row(3) == glam::Vec4::W;
    if valid(old) {
        old
    } else if valid(now) {
        now
    } else {
        glam::Mat4::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::previous_model;
    use glam::{Mat4, Vec3, Vec4};

    #[test]
    fn req_rnd_027_recovered_raster_instance_has_finite_previous_motion() {
        let now = Mat4::from_translation(Vec3::X);
        let old = Mat4::from_translation(Vec3::Y);
        let invalid = Mat4::from_translation(Vec3::splat(f32::NAN));
        let non_affine = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::ZERO);
        assert_eq!(previous_model(now, old), old);
        assert_eq!(previous_model(now, invalid), now);
        assert_eq!(previous_model(now, non_affine), now);
        assert_eq!(previous_model(invalid, non_affine), Mat4::IDENTITY);
    }
}
