//! A block of cells, each with how much of the sky it sees.

use glam::{IVec3, UVec3, Vec3};

use super::Occluders;

/// Cells along each side of a block. Blocks lie on a lattice that is the same in every scene.
pub const BLOCK_CELLS: u32 = 16;

/// How far away something can be and still hide the sky of a cell, in metres. What a block shows
/// depends on nothing farther away.
pub const REACH: f32 = 128.0;

/// Rays of a cell.
const RAYS: usize = 128;

/// The part of the rays that may begin inside of something. With more, the cell is in a wall or in
/// the ground.
const MOST_FROM_INSIDE: f32 = 0.25;

/// Sine and cosine of the golden angle, by which each ray is turned against the one before
/// (a Fibonacci lattice). They are numbers and not calls, as a sine can differ in its last digit
/// from one computer to another, and a block is the same on all.
const TURN: (f32, f32) = (0.675_490_3, -0.737_368_9);

/// Metres of a side of the smallest cells.
const SMALLEST_CELL: f32 = 0.25;

/// Which block of the world, and how large its cells are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPlace {
    /// Its number along each axis. Block 0 begins at 0.
    pub number: IVec3,
    /// How often the smallest cell, of a quarter of a metre, is doubled.
    pub doubled: u32,
}

impl BlockPlace {
    /// Metres of a side of a cell.
    #[must_use]
    pub fn cell_size(&self) -> f32 {
        SMALLEST_CELL * (1_u32 << self.doubled) as f32
    }

    /// Metres of a side of the block.
    #[must_use]
    pub fn size(&self) -> f32 {
        self.cell_size() * BLOCK_CELLS as f32
    }

    /// The middle of a cell in the world.
    #[must_use]
    pub fn middle(&self, cell: UVec3) -> Vec3 {
        let corner = self.number.as_vec3() * self.size();
        corner + (cell.as_vec3() + 0.5) * self.cell_size()
    }
}

/// The cells of a block.
///
/// Each has four numbers from -1 to 1 in eight bits. The last is the part of all directions that is
/// open. The first three are the mean of the open directions, times four, which has a length of 1
/// when one half of all directions is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenBlock {
    pub place: BlockPlace,
    pub cells: Vec<[i8; 4]>,
}

impl OpenBlock {
    /// What the cells of a block see past the `occluders`, which are at least all within
    /// [`REACH`] of it.
    #[must_use]
    pub fn new(place: BlockPlace, occluders: &Occluders) -> Self {
        let rays = directions();
        let mut cells = vec![Open::default(); (BLOCK_CELLS as usize).pow(3)];
        for number in cells_below(BLOCK_CELLS / GROUP) {
            let first = number * GROUP;
            let group = group(place, first, occluders, &rays);
            for (cell, open) in cells_below(GROUP).zip(group) {
                cells[index(first + cell, BLOCK_CELLS)] = open;
            }
        }
        let cells = cells.into_iter().map(stored).collect();
        Self { place, cells }
    }
}

/// How open the sky is around a place.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Open {
    /// The part of all directions.
    part: f32,
    /// The sum of the open directions, by the number of all.
    towards: Vec3,
}

/// Cells along each side of a group.
const GROUP: u32 = 4;

/// All cells of a cube, along x, then y, then z, which is the order in which they are stored.
fn cells_below(side: u32) -> impl Iterator<Item = UVec3> {
    let along = move |z| (0..side).flat_map(move |y| (0..side).map(move |x| UVec3::new(x, y, z)));
    (0..side).flat_map(along)
}

/// The place of a cell in that order.
fn index(cell: UVec3, side: u32) -> usize {
    (cell.x + side * (cell.y + side * cell.z)) as usize
}

/// The cells of a group. Where nothing is near, the sky changes slowly, and the cells between the
/// eight corners follow from them.
fn group(place: BlockPlace, first: UVec3, occluders: &Occluders, rays: &[Vec3; RAYS]) -> Vec<Open> {
    let size = place.cell_size();
    let from = place.middle(first) - size;
    let to = place.middle(first + (GROUP - 1)) + size;
    if occluders.is_near(from, to) {
        let open = |cell| open_at(place.middle(first + cell), size, occluders, rays);
        return cells_below(GROUP).map(open).collect();
    }
    let corner = |corner: UVec3| {
        let middle = place.middle(first + corner * (GROUP - 1));
        seen_from(middle, occluders, rays).unwrap_or_default()
    };
    let corners: Vec<Open> = cells_below(2).map(corner).collect();
    let between = |cell: UVec3| {
        let part = cell.as_vec3() / (GROUP - 1) as f32;
        let mut open = Open::default();
        for (corner, seen) in cells_below(2).zip(&corners) {
            let sides = Vec3::select(corner.cmpeq(UVec3::ONE), part, 1.0 - part);
            open.part += seen.part * sides.element_product();
            open.towards += seen.towards * sides.element_product();
        }
        open
    };
    cells_below(GROUP).map(between).collect()
}

/// Directions that are spread evenly.
fn directions() -> [Vec3; RAYS] {
    let mut around = (1.0_f32, 0.0_f32);
    std::array::from_fn(|index| {
        let up = 1.0 - (2 * index + 1) as f32 / RAYS as f32;
        let flat = (1.0 - up * up).sqrt();
        let direction = Vec3::new(around.0 * flat, up, around.1 * flat);
        let (sine, cosine) = TURN;
        around = (
            around.0 * cosine - around.1 * sine,
            around.0 * sine + around.1 * cosine,
        );
        direction
    })
}

/// What a cell sees. One in a wall sees what the nearest free place sees, so that a surface beside
/// it does not get the dark of the inside.
fn open_at(middle: Vec3, size: f32, occluders: &Occluders, rays: &[Vec3; RAYS]) -> Open {
    let axes = [
        Vec3::Y,
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Z,
        Vec3::NEG_Z,
        Vec3::NEG_Y,
    ];
    let beside = [0.5, 1.0]
        .into_iter()
        .flat_map(|far| axes.map(|axis| axis * far * size));
    let places = std::iter::once(Vec3::ZERO).chain(beside);
    let mut seen = places.filter_map(|beside| seen_from(middle + beside, occluders, rays));
    seen.next().unwrap_or_default()
}

/// What a place sees, or `None` inside of something.
fn seen_from(place: Vec3, occluders: &Occluders, rays: &[Vec3; RAYS]) -> Option<Open> {
    let mut open = Open::default();
    let mut from_inside = 0;
    for ray in rays {
        let way = occluders.follow(place, *ray, REACH);
        from_inside += usize::from(way.from_inside);
        if from_inside as f32 > MOST_FROM_INSIDE * RAYS as f32 {
            return None;
        }
        open.part += way.open;
        open.towards += *ray * way.open;
    }
    let all = RAYS as f32;
    Some(Open {
        part: open.part / all,
        towards: open.towards / all,
    })
}

fn stored(open: Open) -> [i8; 4] {
    let towards = open.towards * 4.0;
    let numbers = [towards.x, towards.y, towards.z, open.part];
    numbers.map(|number| (number.clamp(-1.0, 1.0) * 127.0).round() as i8)
}

#[cfg(test)]
mod tests;
