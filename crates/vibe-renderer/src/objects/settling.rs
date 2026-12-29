//! When an object that moved counts as still again.

use glam::Mat4;

use super::ObjectTable;

/// Frames without moving after which an object counts as still again.
const SETTLE_FRAMES: u32 = 30;

impl ObjectTable {
    /// Turns objects that have not moved for a while into still ones.
    pub(super) fn settle(&mut self) {
        let Self {
            moving,
            objects,
            settled,
            still_casters,
            traced,
            rows,
            frame,
            ..
        } = self;
        moving.retain(|index, last| {
            let moves = frame.wrapping_sub(*last) < SETTLE_FRAMES;
            if !moves {
                let object = &mut objects[*index];
                object.moving = false;
                settled.push(object.bounds);
                let caster = object.is_caster().then_some(object.bounds);
                still_casters.settled.extend(caster);
                let place = &rows[object.row as usize].model;
                traced.settled(object.row, Mat4::from_cols_array_2d(place));
            }
            moves
        });
    }
}
