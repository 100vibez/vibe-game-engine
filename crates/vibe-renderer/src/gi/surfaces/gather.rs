//! Brings together what the rays of a look around found, by the cells of the surfaces.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use glam::Vec3;

use super::place::{level_of_width, levels_at, spacing};
use super::{Place, Role, Surface};

/// How far from a surface the light is read, towards the viewer and along the normal, in widths of
/// a cell: as `light_in_cage` in `probes.wgsl` does.
pub const READ_FROM: (f32, f32) = (0.18, 0.045);

/// What the rays of a look found of a cell.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gathered {
    pub role: Role,
    /// The corners that its surfaces see, a bit for each.
    pub sight: u8,
    /// Which of the 256 ways to see the corners its surfaces have, a bit for each.
    pub views: [u64; 4],
}

/// The cells of the surfaces that rays from `eye` found. Many rays find the same one, and a walk
/// does this every few frames, so nothing is sorted.
pub fn gather(
    eye: Vec3,
    found: impl IntoIterator<Item = Surface>,
) -> HashMap<Place, Gathered, BuildHasherDefault<PlaceHasher>> {
    let mut cells: HashMap<Place, Gathered, _> = HashMap::default();
    for surface in found {
        let (level, next) = levels_at(eye.distance(surface.place));
        let to_eye = (eye - surface.place).normalize_or_zero();
        // The cell that the picture reads, and not the one of the surface: a floor can lie on the
        // border of two.
        let away = to_eye * READ_FROM.0 + surface.normal * READ_FROM.1;
        let of_room = level_of_width(surface.width);
        for wide in level.min(of_room)..=next.unwrap_or(level) {
            let cell = Place::around(surface.place + away * spacing(wide), wide);
            let gathered = cells.entry(cell).or_default();
            gathered.role = gathered.role.or(Role {
                by_distance: wide >= level,
                by_width: wide == of_room,
                // Also the one for a little farther away, or the rays of the probes would read it
                // where the light begins to pass to it.
                leads_on: wide > of_room,
            });
            let (looked_at, sight) = surface.sight;
            if looked_at == wide {
                gathered.sight |= sight;
                gathered.views[usize::from(sight >> 6)] |= 1 << (sight & 63);
            }
        }
    }
    cells
}

/// Mixes the few numbers of a place or of a cell. They come from the scene and not from someone who could
/// choose them to collide.
#[derive(Debug, Default)]
pub struct PlaceHasher(u64);

impl Hasher for PlaceHasher {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u32(u32::from(*byte));
        }
    }

    fn write_u32(&mut self, number: u32) {
        self.0 = (self.0.rotate_left(23) ^ u64::from(number)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn write_i32(&mut self, number: i32) {
        self.write_u32(number as u32);
    }
}
