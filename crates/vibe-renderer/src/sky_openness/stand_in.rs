//! What stands in for the widest blocks that are not there yet.
//!
//! Where a narrower block is missing, the next wider one is read. Nothing is wider than the widest,
//! so such a place would have the light of the full sky. Until its own block comes it gets the
//! nearest cells of a block that is there: a road in a cut stays in a cut.

use std::collections::HashMap;

use glam::{IVec3, UVec3};

use super::block::{cells_below, index};
use super::{BlockPlace, OpenBlock, Window, BLOCK_CELLS};

struct Held {
    block: OpenBlock,
    /// Whether the cells are its own, and not those of another block.
    is_own: bool,
}

/// The blocks with the widest cells that the picture shows.
#[derive(Default)]
pub(super) struct Widest(HashMap<BlockPlace, Held>);

impl Widest {
    pub fn has(&self, block: BlockPlace) -> bool {
        self.0.contains_key(&block)
    }

    /// Takes a block that was made.
    pub fn take(&mut self, block: OpenBlock) {
        let place = block.place;
        let is_own = true;
        self.0.insert(place, Held { block, is_own });
    }

    /// Drops what the window has left, and gives each place without cells those of the nearest
    /// block. Returns the new blocks.
    pub fn follow(&mut self, window: &Window) -> Vec<OpenBlock> {
        let missing = window.blocks().filter(|block| !self.has(*block));
        let new: Vec<_> = missing.filter_map(|place| self.stand_in(place)).collect();
        for block in &new {
            let held = Held {
                block: block.clone(),
                is_own: false,
            };
            self.0.insert(block.place, held);
        }
        self.0.retain(|block, _| window.has(*block));
        new
    }

    /// The cells for a place without a block, from the nearest one that is there. One with its own
    /// cells comes before one with those of another.
    fn stand_in(&self, place: BlockPlace) -> Option<OpenBlock> {
        let order = |held: &&Held| {
            let number = held.block.place.number;
            let far = number.distance_squared(place.number);
            (!held.is_own, far, number.to_array())
        };
        let nearest = self.0.values().min_by_key(order)?;
        Some(nearest_cells(&nearest.block, place))
    }
}

/// A block at another place whose cells are each the nearest one of this block.
fn nearest_cells(block: &OpenBlock, place: BlockPlace) -> OpenBlock {
    let from = (place.number - block.place.number) * BLOCK_CELLS as i32;
    let last = IVec3::splat(BLOCK_CELLS as i32 - 1);
    let nearest = |cell: UVec3| (from + cell.as_ivec3()).clamp(IVec3::ZERO, last).as_uvec3();
    let all: Vec<usize> = cells_below(BLOCK_CELLS)
        .map(|cell| index(nearest(cell), BLOCK_CELLS))
        .collect();
    let words = block.up.len() / block.cells.len();
    let bits = |cell: &usize| &block.up[cell * words..(cell + 1) * words];
    OpenBlock {
        place,
        cells: all.iter().map(|cell| block.cells[*cell]).collect(),
        lit: all.iter().map(|cell| block.lit[*cell]).collect(),
        up: all.iter().flat_map(bits).copied().collect(),
        colour: block.colour,
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn place(x: i32) -> BlockPlace {
        BlockPlace {
            number: IVec3::new(x, 0, 0),
            doubled: 4,
        }
    }

    /// A block whose cells tell where they are, with two numbers of bits each.
    fn numbered(x: i32) -> OpenBlock {
        let side = BLOCK_CELLS as i8;
        let all = 0..BLOCK_CELLS.pow(3);
        let cell = |i: u32| {
            let i = i as i32;
            let side = i32::from(side);
            [i % side, i / side % side, i / side / side, x].map(|part| part as i8)
        };
        OpenBlock {
            place: place(x),
            cells: all.clone().map(cell).collect(),
            lit: all.clone().map(|i| cell(i).map(|part| -part)).collect(),
            up: all.flat_map(|i| [i, i + 5000]).collect(),
            colour: Vec3::X,
        }
    }

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_a_place_without_a_block_gets_the_nearest_cells_of_one_that_is_there() {
        let mut window = Window::new(4);
        window.follow(Vec3::Y);
        let mut widest = Widest::default();
        assert!(
            widest.follow(&window).is_empty(),
            "there is nothing to take"
        );
        widest.take(numbered(0));
        let new = widest.follow(&window);
        assert_eq!(new.len(), 31);
        assert!(window.blocks().all(|block| widest.has(block)));
        assert!(widest.follow(&window).is_empty(), "each comes once");

        let beside = new.iter().find(|block| block.place == place(1));
        let beside = beside.expect("a block");
        let of = numbered(0);
        for (i, cell) in beside.cells.iter().enumerate() {
            // The last cell of the same row.
            let nearest = i - i % 16 + 15;
            assert_eq!(*cell, of.cells[nearest]);
            assert_eq!(beside.lit[i], of.lit[nearest]);
            assert_eq!(
                beside.up[2 * i..2 * i + 2],
                of.up[2 * nearest..2 * nearest + 2]
            );
        }
    }

    #[test]
    fn its_own_cells_come_before_those_of_a_nearer_stand_in() {
        let mut window = Window::new(4);
        window.follow(Vec3::Y);
        let mut widest = Widest::default();
        widest.take(numbered(-2));
        widest.follow(&window);
        // Block 1 holds cells of block -2. A new place beside it takes those of block 0.
        widest.take(numbered(0));
        window.follow(Vec3::new(70.0, 1.0, 0.0));
        let new = widest.follow(&window);
        let of = |x: i32| new.iter().find(|block| block.place == place(x));
        assert_eq!(of(2).expect("a new block").cells[0], [15, 0, 0, 0]);
        assert!(!widest.has(place(-2)), "the window has left it");
    }
}
