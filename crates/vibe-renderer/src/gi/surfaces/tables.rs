//! The probes at surfaces and their cells as the shaders read them (`probe_tables.wgsl`).

use bytemuck::{Pod, Zeroable};

use super::super::grid::FOLLOWING_PROBES;
use super::super::volumes::{ProbeVolumeUniform, MAX_VOLUMES, VOLUME_PROBES_FROM};
use super::{Fade, Place, Seen, SurfaceProbes, NOTHING_BESIDE};

/// Probes at most, with those of the grid and of the volumes.
const MOST_PROBES: u32 = 11_616;
/// Probes that the volumes and the surfaces have between them, after those of the grid.
pub const SURFACE_PROBES: u32 = MOST_PROBES - FOLLOWING_PROBES;
/// Rows of the table of the cells, a power of two.
const ROWS: u32 = 16_384;
/// Cells at most, so that a row is found soon.
pub const MOST_CELLS: usize = ROWS as usize / 2;
/// Rows at most that have a cell: some stay free, where a search ends.
const MOST_ROWS: usize = ROWS as usize / 4 * 3;
/// The state of a row without a cell.
const NO_CELL: u32 = u32::MAX;
/// The bits of the level and of the order in the place of a probe.
const LEVEL_BITS: u32 = 4;
const ORDER_BITS: u32 = 13;

/// A cell in the table.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct Row {
    pub at: [i32; 3],
    /// Its level and its share ([`Fade::state`]), or `u32::MAX` for a row without a cell.
    pub state: u32,
    pub probes: [u16; 8],
}

/// What goes before the places of the probes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Header {
    pub eye: [f32; 3],
    /// The probes that are there.
    pub probes: u32,
    pub clock: u32,
    pub _unused: [u32; 3],
}

/// Where the header is in the buffer, after the volumes of the probes being measured and of the
/// copy.
pub const HEADER_AT: u64 = (2 * MAX_VOLUMES * size_of::<ProbeVolumeUniform>()) as u64;
/// Where the places of the probes are, after the header.
pub const PLACES_AT: u64 = HEADER_AT + size_of::<Header>() as u64;
const PLACES_SIZE: u64 = SURFACE_PROBES as u64 * (size_of::<[i32; 4]>() + size_of::<u32>()) as u64;
/// Bytes of the buffer.
pub const TABLES_SIZE: u64 = PLACES_AT + PLACES_SIZE + ROWS as u64 * size_of::<Row>() as u64;

impl SurfaceProbes {
    /// The bytes after the header: the places of the probes, their order and the cells.
    pub fn tables(&self) -> Vec<u8> {
        let mut places = vec![[0; 4]; SURFACE_PROBES as usize];
        let mut order: Vec<_> = self.probes.values().map(|probe| probe.slot).collect();
        order.sort_unstable();
        let mut turns = vec![0; SURFACE_PROBES as usize];
        for (turn, slot) in (0..).zip(&order) {
            turns[*slot as usize] = turn;
        }
        for (place, probe) in &self.probes {
            let [x, y, z] = place.at;
            let turn = turns[probe.slot as usize] << LEVEL_BITS;
            let beside = probe.beside << (LEVEL_BITS + ORDER_BITS);
            places[probe.slot as usize] = [x, y, z, (place.level | turn | beside) as i32];
        }
        order.resize(SURFACE_PROBES as usize, 0);
        let mut bytes = Vec::with_capacity((TABLES_SIZE - PLACES_AT) as usize);
        bytes.extend_from_slice(bytemuck::cast_slice(&places));
        bytes.extend_from_slice(bytemuck::cast_slice(&order));
        bytes.extend_from_slice(bytemuck::cast_slice(&self.rows()));
        bytes
    }

    /// The cells with their probes. The row of a cell is the first free one from [`row_of`] on.
    pub(super) fn rows(&self) -> Vec<Row> {
        let none = Row {
            at: [0; 3],
            state: NO_CELL,
            probes: [0; 8],
        };
        let mut rows = vec![none; ROWS as usize];
        let counts = |seen: &Seen| {
            seen.placed
                .is_some_and(|placed| placed.fade != Fade::Waiting)
        };
        let shown = (self.cells.iter()).filter(|(_, seen)| counts(seen) || seen.role.leads_on);
        for (cell, seen) in shown.take(MOST_ROWS) {
            let (slots, fade) = (seen.placed).map_or(([0; 8], Fade::Waiting), |placed| {
                (placed.slots, placed.fade)
            });
            let mut row = row_of(*cell) as usize;
            while rows[row].state != NO_CELL {
                row = (row + 1) % ROWS as usize;
            }
            rows[row] = Row {
                at: cell.at,
                state: fade.state(cell.level, seen.role.leads_on, seen.role.by_width),
                probes: slots.map(|slot| (VOLUME_PROBES_FROM + slot) as u16),
            };
        }
        rows
    }
}

const _: () = assert!(NOTHING_BESIDE < 1 << (32 - LEVEL_BITS - ORDER_BITS));
const _: () = assert!(SURFACE_PROBES <= 1 << ORDER_BITS && SURFACE_PROBES <= NOTHING_BESIDE);

/// The first row in which a cell can be. The shaders have the same (`first_surface_row`).
pub fn row_of(cell: Place) -> u32 {
    let mut hash = cell.level.wrapping_mul(0x9e37_79b9);
    for at in cell.at {
        hash = (hash ^ at as u32).wrapping_mul(0x85eb_ca6b);
        hash ^= hash >> 15;
    }
    hash & (ROWS - 1)
}
