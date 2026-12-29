//! A block of cells, each with how much of the sky it sees.

use glam::{IVec3, UVec3, Vec3};

use super::occluders::Wall;
use super::Occluders;
use crate::QualityTier;

/// Cells along each side of a block. Blocks lie on a lattice that is the same in every scene.
pub const BLOCK_CELLS: u32 = 16;

/// How far away something can be and still hide the sky of a cell, in metres, and how far from a
/// wall something can be and still shade it from the sun. [`BlockPlace::depends_on`] has both.
pub const REACH: f32 = 128.0;

/// How finely a cell knows the sky, for what a smooth surface mirrors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Detail {
    /// 64 rays go up. Each stands for about 10 degrees.
    Coarse,
    /// 128 rays go up. A block takes twice as long, and a cell 24 bytes instead of 16.
    Fine,
}

impl Detail {
    /// How finely the cells of a level know the sky.
    #[must_use]
    pub const fn of(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Low | QualityTier::Medium => Self::Coarse,
            QualityTier::High | QualityTier::Ultra => Self::Fine,
        }
    }

    /// Rays of a cell that go up, and as many bits. As many go down.
    #[must_use]
    pub const fn up(self) -> usize {
        match self {
            Self::Coarse => 64,
            Self::Fine => 128,
        }
    }

    /// Whether a drive waits for the widest blocks near the camera, and does not only show what
    /// stands in for them. A fine block takes twice as long to make, and there are more of them. So
    /// other cells stood in for over 50 m of a drive at 60 m/s, and the road was too bright.
    #[must_use]
    pub(crate) const fn waits_on_a_drive(self) -> bool {
        matches!(self, Self::Fine)
    }

    /// Numbers of 32 bits that hold the bits of a cell.
    #[must_use]
    pub const fn words(self) -> usize {
        self.up() / 32
    }
}

/// How far from a wall the way to the sun begins, in metres.
const OFF_THE_WALL: f32 = 0.02;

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

    /// The corners of a box that holds all that the block depends on: what its cells see within
    /// [`REACH`], and what stands between that and the sun within as much again.
    #[must_use]
    pub fn depends_on(&self, to_sun: Option<Vec3>) -> [Vec3; 2] {
        let low = self.number.as_vec3() * self.size();
        // A cell in a wall looks from up to half a cell outside of the block.
        let around = REACH + self.cell_size();
        let shade = to_sun.unwrap_or_default() * REACH;
        [
            low - around + shade.min(Vec3::ZERO),
            low + self.size() + around + shade.max(Vec3::ZERO),
        ]
    }
}

/// The cells of a block.
///
/// Each has four numbers from -1 to 1 in eight bits. The last is the part of all directions that is
/// open. The first three are the mean of the open directions, times four, which has a length of 1
/// when one half of all directions is open.
///
/// [`Self::lit`] is the light of the sun that comes back from what hides the sky, once: for each
/// cell the direction from which it comes, whose length is 1 if all comes from there, and the root
/// of its brightness as a part of the sun's.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenBlock {
    pub place: BlockPlace,
    pub cells: Vec<[i8; 4]>,
    pub lit: Vec<[i8; 4]>,
    /// A bit for each ray that goes up, the steepest first, which is set if it reaches the sky.
    /// Behind a card of leaves it is set in as many of eight cells beside one another as the card
    /// lets through ([`Shares::bits`]).
    /// The four numbers do not hold a narrow strip of sky, which a smooth surface mirrors.
    /// Each cell has [`Detail::words`] numbers.
    pub up: Vec<u32>,
    /// The light of [`Self::lit`] in red, green and blue, of all cells together.
    pub colour: Vec3,
}

impl OpenBlock {
    /// What the cells of a block see past the `occluders`, which are at least all in the box
    /// [`BlockPlace::depends_on`]. `to_sun` is the direction to the sun, if there is one.
    #[must_use]
    pub fn new(
        place: BlockPlace,
        occluders: &Occluders,
        to_sun: Option<Vec3>,
        detail: Detail,
    ) -> Self {
        let begun = Begun::new(place, occluders, to_sun, detail);
        begun.end((0..Begun::PARTS).map(|part| begun.part(part)))
    }
}

/// A block in the making, whose parts can be made on several cores.
pub(super) struct Begun<'a> {
    place: BlockPlace,
    detail: Detail,
    looks: Looks<'a>,
}

/// What the cells of a part of a block see.
pub(super) struct Part(Vec<Seen>);

impl<'a> Begun<'a> {
    /// Parts of a block.
    pub const PARTS: u32 = (BLOCK_CELLS / GROUP).pow(3);

    /// See [`OpenBlock::new`].
    pub fn new(
        place: BlockPlace,
        occluders: &'a Occluders,
        to_sun: Option<Vec3>,
        detail: Detail,
    ) -> Self {
        Self {
            place,
            detail,
            looks: Looks::new(occluders, to_sun, detail),
        }
    }

    /// Makes a part. The parts do not depend on one another.
    pub fn part(&self, number: u32) -> Part {
        let side = BLOCK_CELLS / GROUP;
        let group = UVec3::new(number, number / side, number / side / side) % side;
        Part(self.looks.group(self.place, group * GROUP))
    }

    /// The block, from all its parts in their order.
    pub fn end(&self, parts: impl Iterator<Item = Part>) -> OpenBlock {
        let mut cells = vec![Seen::default(); (BLOCK_CELLS as usize).pow(3)];
        for (group, part) in cells_below(BLOCK_CELLS / GROUP).zip(parts) {
            for (cell, seen) in cells_below(GROUP).zip(part.0) {
                cells[index(group * GROUP + cell, BLOCK_CELLS)] = seen;
            }
        }
        OpenBlock {
            place: self.place,
            colour: cells.iter().map(|seen| seen.colour).sum(),
            lit: cells.iter().map(|seen| stored_lit(seen.lit)).collect(),
            cells: cells.iter().map(|seen| stored(seen.open)).collect(),
            up: cells
                .iter()
                .flat_map(|seen| words(seen.up, self.detail))
                .collect(),
        }
    }
}

/// Light from all directions, as far as four numbers hold it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Around {
    /// Its mean.
    part: f32,
    /// The mean of the directions, each times its light.
    towards: Vec3,
}

/// What a place sees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Seen {
    /// 1 where the sky is open.
    open: Around,
    /// The brightness of what the sun lights, as a part of the sun's.
    lit: Around,
    /// The mean of the same in red, green and blue.
    colour: Vec3,
    /// The bits of the rays that go up and reach the sky.
    up: u128,
}

/// The part of the light that comes along each ray that goes up.
#[derive(Clone, Copy)]
struct Shares([f32; 128]);

impl Shares {
    /// Whether each ray is open for a cell, which is counted from the origin of the world.
    ///
    /// A bit cannot hold a part. So each of the 2 x 2 x 2 cells beside one another asks for another
    /// part, in even steps, and the mean of their bits is right. A mirror reads four or eight of
    /// them at once. Each ray begins at another step.
    fn bits(&self, cell: IVec3) -> u128 {
        let [x, y, z] = cell.to_array().map(|along| (along & 1) as f32);
        let of_cell = x / 2.0 + z / 4.0 + y / 8.0;
        let is_open = |(number, part): (usize, &f32)| {
            let of_ray = number as f32 * RAY_STEP;
            *part > (of_cell + of_ray).fract()
        };
        let rays = self.0.iter().enumerate();
        rays.fold(0, |all, ray| all | u128::from(is_open(ray)) << ray.0)
    }
}

/// How far the first step of a ray is from that of the one before: the root of 2, less 1. Numbers of
/// rays beside one another differ by 5, 8, 13 or 21, for which the golden number would give the same
/// step again.
const RAY_STEP: f32 = 0.414_213_56;

impl Around {
    fn add(&mut self, other: Self, times: f32) {
        self.part += other.part * times;
        self.towards += other.towards * times;
    }
}

impl Seen {
    /// Adds the light. The bits have no mean and stay.
    fn add(&mut self, other: &Self, times: f32) {
        self.open.add(other.open, times);
        self.lit.add(other.lit, times);
        self.colour += other.colour * times;
    }
}

/// Cells along each side of a group.
const GROUP: u32 = 4;

/// All cells of a cube, along x, then y, then z, which is the order in which they are stored.
pub(super) fn cells_below(side: u32) -> impl Iterator<Item = UVec3> {
    let along = move |z| (0..side).flat_map(move |y| (0..side).map(move |x| UVec3::new(x, y, z)));
    (0..side).flat_map(along)
}

/// The number of a cell from the origin of the world, by its middle.
fn number_of(middle: Vec3, size: f32) -> IVec3 {
    (middle / size).floor().as_ivec3()
}

/// The place of a cell in that order.
pub(super) fn index(cell: UVec3, side: u32) -> usize {
    (cell.x + side * (cell.y + side * cell.z)) as usize
}

/// Directions that are spread evenly, the steepest first. The first half goes up.
pub(super) fn directions(detail: Detail) -> Vec<Vec3> {
    let count = 2 * detail.up();
    let mut around = (1.0_f32, 0.0_f32);
    let next = move |index: usize| {
        let up = 1.0 - (2 * index + 1) as f32 / count as f32;
        let flat = (1.0 - up * up).sqrt();
        let direction = Vec3::new(around.0 * flat, up, around.1 * flat);
        let (sine, cosine) = TURN;
        around = (
            around.0 * cosine - around.1 * sine,
            around.0 * sine + around.1 * cosine,
        );
        direction
    };
    (0..count).map(next).collect()
}

/// How bright a colour is to the eye.
pub(super) const BRIGHTNESS: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// The rays of a cell, and what they meet.
struct Looks<'a> {
    occluders: &'a Occluders,
    to_sun: Option<Vec3>,
    rays: Vec<Vec3>,
}

impl<'a> Looks<'a> {
    fn new(occluders: &'a Occluders, to_sun: Option<Vec3>, detail: Detail) -> Self {
        Self {
            occluders,
            to_sun,
            rays: directions(detail),
        }
    }

    /// The cells of a group. Where nothing is near, the light changes slowly, and the cells
    /// between the eight corners follow from them.
    fn group(&self, place: BlockPlace, first: UVec3) -> Vec<Seen> {
        let size = place.cell_size();
        let from = place.middle(first) - size;
        let to = place.middle(first + (GROUP - 1)) + size;
        if self.occluders.is_near(from, to) {
            let seen = |cell| self.of_cell(place.middle(first + cell), size);
            return cells_below(GROUP).map(seen).collect();
        }
        let corner = |corner: UVec3| {
            let middle = place.middle(first + corner * (GROUP - 1));
            let closed = (Seen::default(), Shares([0.0; 128]));
            self.from(middle).unwrap_or(closed)
        };
        let corners: Vec<(Seen, Shares)> = cells_below(2).map(corner).collect();
        let between = |cell: UVec3| {
            let part = cell.as_vec3() / (GROUP - 1) as f32;
            let mut all = Seen::default();
            for (corner, (seen, _)) in cells_below(2).zip(&corners) {
                let sides = Vec3::select(corner.cmpeq(UVec3::ONE), part, 1.0 - part);
                all.add(seen, sides.element_product());
            }
            // A bit has no mean, so the bits are those of the nearest corner.
            let nearest = Vec3::select(part.cmpgt(Vec3::splat(0.5)), Vec3::ONE, Vec3::ZERO);
            let (_, shares) = &corners[index(nearest.as_uvec3(), 2)];
            all.up = shares.bits(number_of(place.middle(first + cell), size));
            all
        };
        cells_below(GROUP).map(between).collect()
    }

    /// What a cell sees. One in a wall sees what the nearest free place sees, so that a surface
    /// beside it does not get the dark of the inside.
    fn of_cell(&self, middle: Vec3, size: f32) -> Seen {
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
        let mut seen = places.filter_map(|beside| self.from(middle + beside));
        let Some((mut seen, shares)) = seen.next() else {
            return Seen::default();
        };
        seen.up = shares.bits(number_of(middle, size));
        seen
    }

    /// What a place sees, or `None` inside of something.
    fn from(&self, place: Vec3) -> Option<(Seen, Shares)> {
        let mut seen = Seen::default();
        let mut shares = Shares([0.0; 128]);
        let mut from_inside = 0;
        let count = self.rays.len();
        for (number, ray) in self.rays.iter().enumerate() {
            let way = self.occluders.follow(place, *ray, REACH);
            from_inside += usize::from(way.from_inside);
            if from_inside as f32 > MOST_FROM_INSIDE * count as f32 {
                return None;
            }
            let one = |part: f32| Around {
                part,
                towards: *ray * part,
            };
            let colour = way
                .wall
                .map(|wall| self.lit(place + *ray * wall.distance, &wall));
            let colour = colour.unwrap_or_default();
            let of_ray = Seen {
                open: one(way.open),
                lit: one(colour.dot(BRIGHTNESS)),
                colour,
                up: 0,
            };
            seen.add(&of_ray, 1.0 / count as f32);
            if number < count / 2 {
                shares.0[number] = way.open;
            }
        }
        Some((seen, shares))
    }

    /// The light of the sun that a wall sends back, as a part of the sun's.
    fn lit(&self, place: Vec3, wall: &Wall) -> Vec3 {
        let Some(to_sun) = self.to_sun else {
            return Vec3::ZERO;
        };
        let cosine = wall.normal.dot(to_sun);
        if cosine <= 0.0 {
            return Vec3::ZERO;
        }
        let sun = self
            .occluders
            .light_along(place + wall.normal * OFF_THE_WALL, to_sun, REACH);
        wall.albedo * (cosine * sun * wall.through)
    }
}

fn stored(open: Around) -> [i8; 4] {
    let towards = open.towards * 4.0;
    let numbers = [towards.x, towards.y, towards.z, open.part];
    numbers.map(|number| (number.clamp(-1.0, 1.0) * 127.0).round() as i8)
}

/// The bits in numbers of 32, the lowest first.
fn words(bits: u128, detail: Detail) -> impl Iterator<Item = u32> {
    (0..detail.words()).map(move |word| (bits >> (32 * word)) as u32)
}

fn stored_lit(lit: Around) -> [i8; 4] {
    let direction = lit.towards / lit.part.max(1e-6);
    let numbers = [direction.x, direction.y, direction.z, lit.part.sqrt()];
    numbers.map(|number| (number.clamp(-1.0, 1.0) * 127.0).round() as i8)
}

#[cfg(test)]
mod tests;
