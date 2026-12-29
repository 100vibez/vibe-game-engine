//! What the shader of surfaces knows of the windows.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::up_table::{up_rays, UP};
use super::{BlockPlace, Window, WINDOW_BLOCKS};

/// Sizes of cells that a frame has at the most.
const MAX_LEVELS: usize = 4;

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
    padding: [u32; 2],
    /// What the light of the sun becomes when it comes back, at a brightness of 1.
    sunlit: [f32; 4],
    /// The directions of the rays that go up.
    rays: [[f32; 4]; UP],
}

impl OpenSkyUniform {
    /// The windows, the narrowest first, and how far each block is `shown`. `sunlit` is the colour
    /// of the light of the sun that comes back, with a brightness of 1.
    pub fn new<'a>(
        windows: impl Iterator<Item = &'a Window>,
        shown: impl Fn(BlockPlace) -> f32,
        sunlit: Vec3,
    ) -> Self {
        let mut uniform = Self::zeroed();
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
        uniform.sunlit = sunlit.extend(0.0).to_array();
        uniform.rays = up_rays().map(|ray| ray.extend(0.0).to_array());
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
        let uniform = OpenSkyUniform::new([&window].into_iter(), shown, Vec3::ONE);
        assert_eq!((uniform.count, uniform.whole), (1, 0));
        let all = OpenSkyUniform::new([&window].into_iter(), |_| 1.0, Vec3::ONE);
        assert_eq!(all.whole, 1);
        assert_eq!(uniform.levels[0].shown[index(one - first)], 1.0);
        assert_eq!(uniform.levels[0].shown.iter().sum::<f32>(), 1.0);
        assert_eq!(size_of::<OpenSkyUniform>(), 1632);
    }
}
