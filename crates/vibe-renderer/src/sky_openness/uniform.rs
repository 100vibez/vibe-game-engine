//! What the shader of surfaces knows of the windows.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::up_table::up_rays;
use super::{BlockPlace, Detail, Window, WINDOW_BLOCKS};

/// Sizes of cells that a frame has at the most.
const MAX_LEVELS: usize = 4;

/// Rays that go up, at the most.
const MAX_UP: usize = Detail::Fine.up();

/// Blocks of a window.
const BLOCKS: usize = (WINDOW_BLOCKS.x * WINDOW_BLOCKS.y * WINDOW_BLOCKS.z) as usize;

/// NOTE: must match `OpenLevel` in `surface/indirect_sky_open.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct LevelUniform {
    corner: [f32; 3],
    cell_size: f32,
    shown: [f32; BLOCKS],
}

/// NOTE: must match `OpenSky` in `surface/indirect_sky_open.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct OpenSkyUniform {
    levels: [LevelUniform; MAX_LEVELS],
    count: u32,
    /// A bit for each level of which every block is shown.
    whole: u32,
    /// Where the camera is along x and z.
    eye: [f32; 2],
    /// What the light of the sun becomes when it comes back, at a brightness of 1.
    sunlit: [f32; 3],
    /// How far the bit of a ray counts around it, as 1 minus a cosine.
    ray_width: f32,
    /// The directions of the rays that go up.
    rays: [[f32; 4]; MAX_UP],
}

/// How far the bit of a ray counts around it, as 1 minus a cosine: about the half of the way to
/// the next ray.
fn ray_width(detail: Detail) -> f32 {
    0.736 / detail.up() as f32
}

impl OpenSkyUniform {
    /// The windows, the narrowest first, and how far each block is `shown`. `sunlit` is the colour
    /// of the light of the sun that comes back, with a brightness of 1. `eye` is the place that
    /// the windows follow.
    pub fn new<'a>(
        eye: Vec3,
        windows: impl Iterator<Item = &'a Window>,
        shown: impl Fn(BlockPlace) -> f32,
        sunlit: Vec3,
        detail: Detail,
    ) -> Self {
        let mut uniform = Self::zeroed();
        uniform.eye = [eye.x, eye.z];
        for (level, window) in uniform.levels.iter_mut().zip(windows) {
            let Some([corner, _]) = window.corners() else {
                break;
            };
            level.corner = corner.to_array();
            level.cell_size = window.cell_size();
            for (value, block) in level.shown.iter_mut().zip(window.blocks()) {
                *value = shown(block);
            }
            let is_whole = level.shown.iter().all(|shown| *shown >= 1.0);
            uniform.whole |= u32::from(is_whole) << uniform.count;
            uniform.count += 1;
        }
        uniform.sunlit = sunlit.to_array();
        uniform.ray_width = ray_width(detail);
        for (to, ray) in uniform.rays.iter_mut().zip(up_rays(detail)) {
            *to = ray.extend(0.0).to_array();
        }
        uniform
    }
}

/// The place of a block among those of a window, as the shader counts them.
#[cfg(test)]
fn index(block: glam::IVec3) -> usize {
    (block.x + WINDOW_BLOCKS.x * (block.y + WINDOW_BLOCKS.y * block.z)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::IVec3;

    #[test]
    fn the_blocks_of_a_window_are_counted_as_the_shader_does() {
        let mut window = Window::new(2);
        window.follow(Vec3::new(100.0, 3.0, -50.0));
        let first = window.blocks().next().expect("a block").number;
        for (number, block) in window.blocks().enumerate() {
            assert_eq!(index(block.number - first), number);
        }
        let one = first + IVec3::new(2, 1, 3);
        let shown = |block: BlockPlace| f32::from(block.number == one);
        let uniform = OpenSkyUniform::new(
            Vec3::ZERO,
            [&window].into_iter(),
            shown,
            Vec3::ONE,
            Detail::Coarse,
        );
        assert_eq!((uniform.count, uniform.whole), (1, 0));
        let all = OpenSkyUniform::new(
            Vec3::ZERO,
            [&window].into_iter(),
            |_| 1.0,
            Vec3::ONE,
            Detail::Fine,
        );
        assert_eq!(all.whole, 1);
        assert_eq!(uniform.rays[64..], [[0.0; 4]; 64]);
        assert_eq!(uniform.levels[0].shown[index(one - first)], 1.0);
        assert_eq!(uniform.levels[0].shown.iter().sum::<f32>(), 1.0);
        assert_eq!(size_of::<OpenSkyUniform>(), 2656);
    }
}
