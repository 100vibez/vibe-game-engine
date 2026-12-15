//! How far the runs of the sprites are drawn from their places: one uniform for each shift of
//! the frame, which a draw call chooses by its offset in the buffer (REQ-RND-070).

use crate::kept_buffer::KeptBuffer;
use crate::sprite::{SpriteRun, SpriteShift};

/// The bytes of a shift as the shader reads it: now and before, each in a `vec4`.
pub(super) const SHIFT_SIZE: u64 = 32;

/// The shifts of the runs of a frame, in one buffer. The first is none, so that a frame without
/// shifts writes the buffer once and never again.
pub(super) struct Shifts {
    buffer: KeptBuffer,
    /// The bytes from one shift to the next: the alignment that the device asks of an offset.
    stride: u64,
}

impl Shifts {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        Self {
            buffer: KeptBuffer::new("Sprite Shifts", wgpu::BufferUsages::UNIFORM),
            stride: alignment.max(SHIFT_SIZE),
        }
    }

    /// Writes the shifts of `runs`, and returns the buffer and the offset in it for each run.
    pub(super) fn write(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        runs: &[SpriteRun],
    ) -> Option<(&wgpu::Buffer, Vec<u32>)> {
        let (known, places) = distinct(runs.iter().map(|run| &run.shift));
        let stride = self.stride as usize;
        let mut bytes = vec![0_u8; known.len() * stride];
        for (shift, at) in known.iter().zip(bytes.chunks_exact_mut(stride)) {
            let [x, y, z] = shift.now;
            let [bx, by, bz] = shift.before;
            let numbers = [x, y, z, 0.0, bx, by, bz, 0.0];
            at[..SHIFT_SIZE as usize].copy_from_slice(bytemuck::cast_slice(&numbers));
        }
        self.buffer.write(device, queue, &bytes);
        let offsets = places.into_iter().map(|place| place * self.stride as u32);
        let offsets = offsets.collect();
        self.buffer.buffer.as_ref().map(|buffer| (buffer, offsets))
    }
}

/// The shifts of the runs, each once with none first, and the place of the shift of each run
/// among them. There are as many as layers that follow the camera, so a search is enough.
fn distinct<'a>(shifts: impl Iterator<Item = &'a SpriteShift>) -> (Vec<SpriteShift>, Vec<u32>) {
    let mut known = vec![SpriteShift::default()];
    let mut place_of = |shift: &SpriteShift| {
        let found = known.iter().position(|known| known == shift);
        let at = found.unwrap_or_else(|| {
            known.push(*shift);
            known.len() - 1
        });
        at as u32
    };
    let places = shifts.map(&mut place_of).collect();
    (known, places)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shift(x: f32) -> SpriteShift {
        SpriteShift {
            now: [x, 0.0, 0.0],
            before: [x - 1.0, 0.0, 0.0],
        }
    }

    // REQ-RND-070
    #[test]
    fn req_rnd_070_runs_with_the_same_shift_share_its_place_and_none_is_first() {
        let shifts = [shift(3.0), SpriteShift::default(), shift(3.0), shift(-2.0)];
        let (known, places) = distinct(shifts.iter());
        assert_eq!(known, [SpriteShift::default(), shift(3.0), shift(-2.0)]);
        assert_eq!(places, [1, 0, 1, 2]);
    }
}
