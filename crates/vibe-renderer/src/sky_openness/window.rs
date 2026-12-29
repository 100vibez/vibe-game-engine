//! Which blocks the texture of one size of cells holds.

use glam::{IVec3, UVec3, Vec3};

use super::{BlockPlace, BLOCK_CELLS};

/// Blocks along each axis of a window.
pub const WINDOW_BLOCKS: IVec3 = IVec3::new(4, 2, 4);

/// The part of a block by which the camera has to pass a border before the window moves, so that it
/// does not go back and forth while the camera stands on one.
const PASSED: f32 = 0.125;

/// The blocks around the camera, with cells of one size.
///
/// A block has the same place in the texture as long as it is in the window: what leaves on one
/// side makes room for what comes on the other, and nothing else is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    doubled: u32,
    /// The number of the first block along each axis.
    first: Option<IVec3>,
}

impl Window {
    /// A window that holds nothing yet, with cells of a quarter of a metre that is `doubled` so
    /// often.
    #[must_use]
    pub fn new(doubled: u32) -> Self {
        Self {
            doubled,
            first: None,
        }
    }

    fn place(&self, number: IVec3) -> BlockPlace {
        BlockPlace {
            number,
            doubled: self.doubled,
        }
    }

    /// Metres of a side of a cell.
    #[must_use]
    pub fn cell_size(&self) -> f32 {
        self.place(IVec3::ZERO).cell_size()
    }

    /// The blocks of the window, along x, then y, then z.
    pub fn blocks(&self) -> impl Iterator<Item = BlockPlace> + '_ {
        let numbers = self.first.into_iter().flat_map(numbers_from);
        numbers.map(|number| self.place(number))
    }

    /// Moves the window with the camera. Returns the blocks that came into it, those nearest to
    /// the camera first.
    pub fn follow(&mut self, eye: Vec3) -> Vec<BlockPlace> {
        let size = self.place(IVec3::ZERO).size();
        let half = WINDOW_BLOCKS.as_vec3() / 2.0;
        // The border between two blocks that is nearest to the eye is in the middle.
        let wanted = eye / size - half;
        let nearest = wanted.round();
        let first = match self.first {
            Some(old) => {
                let stays = (wanted - old.as_vec3())
                    .abs()
                    .cmple(Vec3::splat(0.5 + PASSED));
                Vec3::select(stays, old.as_vec3(), nearest).as_ivec3()
            }
            None => nearest.as_ivec3(),
        };
        let old = self.first.replace(first);
        let was_there = |number: &IVec3| old.is_some_and(|old| is_in(old, *number));
        let mut new: Vec<_> = numbers_from(first).filter(|n| !was_there(n)).collect();
        let far = |number: &IVec3| ((number.as_vec3() + 0.5) * size).distance_squared(eye);
        new.sort_by(|a, b| far(a).total_cmp(&far(b)));
        new.into_iter().map(|number| self.place(number)).collect()
    }

    /// Whether the window has a block. One that was asked for can come when the camera is
    /// elsewhere.
    #[must_use]
    pub fn has(&self, block: BlockPlace) -> bool {
        block.doubled == self.doubled && self.first.is_some_and(|first| is_in(first, block.number))
    }

    /// The first cell of a block in the texture.
    #[must_use]
    pub fn cell_of(block: BlockPlace) -> UVec3 {
        block.number.rem_euclid(WINDOW_BLOCKS).as_uvec3() * BLOCK_CELLS
    }

    /// The number of a block among those of its window, wherever the window is. NOTE: must match
    /// `up_bits` in `surface/indirect_sky_open.wgsl`.
    #[must_use]
    pub fn slot_of(block: BlockPlace) -> u32 {
        let at = block.number.rem_euclid(WINDOW_BLOCKS);
        (at.x + WINDOW_BLOCKS.x * (at.y + WINDOW_BLOCKS.y * at.z)) as u32
    }

    /// The corners of the window in the world.
    #[must_use]
    pub fn corners(&self) -> Option<[Vec3; 2]> {
        let size = self.place(IVec3::ZERO).size();
        let first = self.first?;
        Some([first, first + WINDOW_BLOCKS].map(|number| number.as_vec3() * size))
    }
}

fn is_in(first: IVec3, number: IVec3) -> bool {
    let from = number - first;
    from.cmpge(IVec3::ZERO).all() && from.cmplt(WINDOW_BLOCKS).all()
}

fn numbers_from(first: IVec3) -> impl Iterator<Item = IVec3> {
    let count = WINDOW_BLOCKS;
    let along =
        move |z| (0..count.y).flat_map(move |y| (0..count.x).map(move |x| IVec3::new(x, y, z)));
    (0..count.z)
        .flat_map(along)
        .map(move |number| first + number)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_a_drive_asks_once_for_each_block_and_none_loses_its_place() {
        let mut window = Window::new(2);
        let mut held: HashSet<BlockPlace> = HashSet::new();
        let mut asked = 0;
        // 1.9 km at 20 m/s, 60 frames a second, on a road that climbs.
        for frame in 0..5700 {
            let along = frame as f32 / 3.0;
            let eye = Vec3::new(along, along * 0.05, along * -0.3);
            let new = window.follow(eye);
            asked += new.len();
            held.retain(|block| window.has(*block));
            for block in new {
                assert!(held.insert(block), "asked twice: {block:?}");
            }
            assert_eq!(held.len(), 32);
            let places: HashSet<UVec3> = held.iter().map(|b| Window::cell_of(*b)).collect();
            assert_eq!(places.len(), 32, "two blocks at one place of the texture");
            // At least a block and three eighths to each side, and three eighths up and down.
            // NOTE: `OPEN_REACH` in `surface/indirect_sky_open.wgsl` counts on it.
            let [low, high] = window.corners().expect("a window");
            let room = (eye - low).min(high - eye);
            assert!(room.x > 21.9 && room.z > 21.9 && room.y > 5.9, "{room}");
        }
        assert!(asked < 2000, "{asked} blocks");
    }

    #[test]
    fn a_camera_on_a_border_asks_for_nothing() {
        let mut window = Window::new(0);
        assert_eq!(window.follow(Vec3::new(2.0, 2.0, 2.0)).len(), 32);
        for frame in 0..60 {
            let sway = if frame % 2 == 0 { 0.2 } else { -0.2 };
            assert_eq!(window.follow(Vec3::splat(2.0 + sway)), []);
        }
        // The nearest come first.
        let new = window.follow(Vec3::new(200.0, 2.0, 2.0));
        let far = |b: &BlockPlace| {
            b.middle(UVec3::splat(8))
                .distance(Vec3::new(200.0, 2.0, 2.0))
        };
        assert!(far(&new[0]) < far(&new[31]));
    }
}
