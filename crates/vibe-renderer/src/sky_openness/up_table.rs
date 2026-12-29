//! What a shader needs to find the bits of a cell around a direction ([`OpenBlock::up`]).
//!
//! [`OpenBlock::up`]: super::OpenBlock::up

use glam::{Vec2, Vec3};

use super::block::{directions, Detail};

/// Directions along each side of the table. NOTE: must match `UP_TABLE` in
/// `surface/indirect_sky_open.wgsl`.
const SIDE: usize = 64;

/// Rays that a direction reads.
const NEAREST: usize = 5;

/// Pairs of numbers before the bits of the cells. NOTE: must match `UP_HEAD` in the shader.
pub(crate) const UP_HEAD: usize = SIDE * SIDE;

/// The directions of the rays that go up, the steepest first.
pub(super) fn up_rays(detail: Detail) -> Vec<Vec3> {
    let mut rays = directions(detail);
    rays.truncate(detail.up());
    rays
}

/// The direction of a place from -1 to 1 along each side of the table.
fn direction_at(place: Vec2) -> Vec3 {
    let flat = Vec2::new(place.x + place.y, place.x - place.y) / 2.0;
    let up = 1.0 - flat.x.abs() - flat.y.abs();
    Vec3::new(flat.x, up, flat.y).normalize()
}

/// The head of the buffer: for each direction of the table the numbers of the rays that are nearest
/// to it, the nearest first: four with seven bits each, and the last in the second of the pair.
pub(crate) fn up_table(detail: Detail) -> Vec<[u32; 2]> {
    let rays = up_rays(detail);
    let nearest = |index: usize| {
        let at = Vec2::new((index % SIDE) as f32, (index / SIDE) as f32);
        let direction = direction_at((at + 0.5) * 2.0 / SIDE as f32 - 1.0);
        let mut numbers: Vec<u32> = (0..rays.len() as u32).collect();
        let near = |number: &u32| rays[*number as usize].dot(direction);
        numbers.sort_by(|a, b| near(b).total_cmp(&near(a)));
        let packed = |numbers: &[u32]| numbers.iter().rev().fold(0, |all, one| all << 7 | one);
        [packed(&numbers[..NEAREST - 1]), numbers[NEAREST - 1]]
    };
    (0..SIDE * SIDE).map(nearest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rays of a direction, as the shader finds them.
    fn read_at(table: &[[u32; 2]], direction: Vec3) -> Vec<usize> {
        let square = direction / (direction.x.abs() + direction.y + direction.z.abs());
        let place = Vec2::new(square.x + square.z, square.x - square.z);
        let at = ((place * 0.5 + 0.5) * SIDE as f32).min(Vec2::splat(SIDE as f32 - 1.0));
        let [four, last] = table[at.x as usize + SIDE * at.y as usize];
        let ray = |number: usize| (four >> (number * 7) & 127) as usize;
        (0..NEAREST - 1).map(ray).chain([last as usize]).collect()
    }

    /// The two rays that count most are always among those that are read.
    fn check(detail: Detail) {
        let table = up_table(detail);
        assert_eq!(table.len(), UP_HEAD);
        let rays = up_rays(detail);
        for index in 0..4000 {
            let part = (index as f32 + 0.5) / 4000.0;
            let (sine, cosine) = (index as f32 * 2.4).sin_cos();
            let flat = (1.0 - part * part).sqrt();
            let direction = Vec3::new(cosine * flat, part, sine * flat);
            let read = read_at(&table, direction);
            let near = |ray: &usize| rays[*ray].dot(direction);
            let mut all: Vec<usize> = (0..rays.len()).collect();
            all.sort_by(|a, b| near(b).total_cmp(&near(a)));
            assert!(all[..2].iter().all(|ray| read.contains(ray)), "{direction}");
        }
    }

    // REQ-RND-156, criterion 2
    #[test]
    fn req_rnd_156_every_direction_finds_the_rays_around_it() {
        check(Detail::Coarse);
        check(Detail::Fine);
    }
}
