//! Which small bodies may be behind another small one.

use std::ops::RangeInclusive;

use glam::{UVec2, Vec2};

/// How far a body reaches at most that is in [`Cells`], in pixels. A ball that is drawn wider reaches
/// less. The few long ones are compared with all, as they would make every cell large.
const MOST_REACH: f32 = 12.0;
/// The most cells of [`Cells`] along a side.
const MOST_CELLS: f32 = 128.0;

/// A body of a few pixels, as the camera sees it.
#[derive(Debug, Clone, Copy)]
pub(in crate::bloom) struct Small {
    pub row: usize,
    /// Where it is in the picture, in pixels.
    pub place: Vec2,
    /// How far from there it is drawn, and read, in pixels.
    pub reach: f32,
    /// How far from the camera its nearest point is.
    pub front: f32,
    /// Whether another one may hide a part of it that is not nearer than `front`
    /// ([`super::wider::Wider::is_long`]). It is asked in every frame, so that nothing changes at
    /// once when a third body comes near.
    pub is_long: bool,
}

impl Small {
    /// Whether another body may hide a part of this one.
    fn is_behind(&self, other: &Self) -> bool {
        other.front < self.front
            && other.place.distance_squared(self.place) < (other.reach + self.reach).powi(2)
    }
}

/// The rows of the bodies that another one of them may hide.
pub(in crate::bloom) fn rows_behind(bodies: &[Small]) -> impl Iterator<Item = usize> + '_ {
    let cells = Cells::of(bodies);
    let behind = move |body: &&Small| {
        if body.is_long || body.reach > MOST_REACH {
            return body.is_long || bodies.iter().any(|other| body.is_behind(other));
        }
        let mut near = cells.near(body);
        near.any(|other| body.is_behind(&bodies[other]))
    };
    bodies.iter().filter(behind).map(|body| body.row)
}

/// Squares of the picture, each with the bodies that are in it. Only bodies in the same square or
/// in one beside it can reach each other, so not every pair has to be compared. Bodies that reach
/// farther than [`MOST_REACH`] are in none of them.
struct Cells {
    corner: Vec2,
    /// Pixels of a side of a square.
    size: f32,
    count: UVec2,
    /// Where the bodies of each square begin in `bodies`, and the end of the last.
    first: Vec<usize>,
    bodies: Vec<usize>,
    /// The front of the nearest body of each square.
    nearest: Vec<f32>,
    /// The bodies that reach too far for the squares.
    far_reaching: Vec<usize>,
}

impl Cells {
    fn of(bodies: &[Small]) -> Self {
        let places = bodies.iter().map(|body| body.place);
        let corner = places.clone().reduce(Vec2::min).unwrap_or_default();
        let sides = places.reduce(Vec2::max).unwrap_or_default() - corner;
        let reaches = bodies.iter().map(|body| body.reach);
        let reach = reaches.filter(|reach| *reach <= MOST_REACH);
        let reach = reach.fold(1.0, f32::max);
        let size = (2.0 * reach).max(sides.max_element() / MOST_CELLS);
        let mut cells = Self {
            corner,
            size,
            count: (sides / size).as_uvec2() + 1,
            first: Vec::new(),
            nearest: Vec::new(),
            bodies: Vec::new(),
            far_reaching: Vec::new(),
        };
        cells.fill(bodies);
        cells
    }

    fn fill(&mut self, bodies: &[Small]) {
        let (near, far): (Vec<_>, Vec<_>) =
            (0..bodies.len()).partition(|&body| bodies[body].reach <= MOST_REACH);
        let place = |&body: &usize| self.index(self.cell(&bodies[body]));
        let places: Vec<usize> = near.iter().map(place).collect();
        self.far_reaching = far;
        self.bodies = vec![0; near.len()];
        let count = self.count.element_product() as usize;
        self.first = vec![0; count + 1];
        self.nearest = vec![f32::MAX; count];
        for (&body, &place) in near.iter().zip(&places) {
            self.first[place + 1] += 1;
            self.nearest[place] = self.nearest[place].min(bodies[body].front);
        }
        for i in 1..self.first.len() {
            self.first[i] += self.first[i - 1];
        }
        let mut next = self.first.clone();
        for (body, place) in near.into_iter().zip(places) {
            self.bodies[next[place]] = body;
            next[place] += 1;
        }
    }

    fn cell(&self, body: &Small) -> UVec2 {
        let cell = (body.place - self.corner) / self.size;
        cell.as_uvec2().min(self.count - 1)
    }

    fn index(&self, cell: UVec2) -> usize {
        (cell.y * self.count.x + cell.x) as usize
    }

    /// The bodies of the square of a body and of those around it, without the squares that have
    /// none before it, and the bodies that are in no square. For a body that reaches no farther than
    /// [`MOST_REACH`].
    fn near(&self, body: &Small) -> impl Iterator<Item = usize> + '_ {
        let cell = self.cell(body);
        let around = |at: u32, count: u32| -> RangeInclusive<u32> {
            at.saturating_sub(1)..=(at + 1).min(count - 1)
        };
        let across = around(cell.x, self.count.x);
        let squares = around(cell.y, self.count.y)
            .flat_map(move |y| across.clone().map(move |x| self.index(UVec2::new(x, y))));
        let front = body.front;
        squares
            .filter(move |&square| self.nearest[square] < front)
            .flat_map(|square| &self.bodies[self.first[square]..self.first[square + 1]])
            .chain(&self.far_reaching)
            .copied()
    }
}
