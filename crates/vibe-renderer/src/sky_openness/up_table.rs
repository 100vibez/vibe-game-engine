//! What a shader needs to find the bits of a cell around a direction ([`OpenBlock::up`]).
//!
//! [`OpenBlock::up`]: super::OpenBlock::up

use glam::{Vec2, Vec3};

use super::block::{directions, RAYS};

/// Rays that go up, and as many bits of a cell.
const UP: usize = RAYS / 2;

/// Directions along each side of the table. NOTE: must match `UP_TABLE` in
/// `surface/indirect_sky_open.wgsl`.
const SIDE: usize = 16;

/// Rays that a direction reads.
const NEAREST: usize = 10;

/// Pairs of numbers before the bits of the cells. NOTE: must match `UP_HEAD` in the shader.
pub(crate) const UP_HEAD: usize = UP + SIDE * SIDE;

/// The direction of a place from -1 to 1 along each side of the table.
fn direction_at(place: Vec2) -> Vec3 {
    let flat = Vec2::new(place.x + place.y, place.x - place.y) / 2.0;
    let up = 1.0 - flat.x.abs() - flat.y.abs();
    Vec3::new(flat.x, up, flat.y).normalize()
}

/// The head of the buffer: the direction of each ray that goes up, then for each direction of the
/// table the numbers of the rays that are nearest to it, with six bits each and five in a number.
pub(crate) fn up_table() -> Vec<[u32; 2]> {
    let rays = directions();
    let rays = &rays[..UP];
    let ray = |ray: &Vec3| {
        let [x, z] = [ray.x, ray.z].map(|part| (part * 32767.0).round() as i16 as u16);
        [u32::from(x) | u32::from(z) << 16, ray.y.to_bits()]
    };
    let nearest = |index: usize| {
        let at = Vec2::new((index % SIDE) as f32, (index / SIDE) as f32);
        let direction = direction_at((at + 0.5) * 2.0 / SIDE as f32 - 1.0);
        let mut numbers: [u32; UP] = std::array::from_fn(|number| number as u32);
        let near = |number: &u32| rays[*number as usize].dot(direction);
        numbers.sort_by(|a, b| near(b).total_cmp(&near(a)));
        let packed = |numbers: &[u32]| numbers.iter().rev().fold(0, |all, one| all << 6 | one);
        let (first, second) = numbers[..NEAREST].split_at(NEAREST / 2);
        [packed(first), packed(second)]
    };
    let table = (0..SIDE * SIDE).map(nearest);
    rays.iter().map(ray).chain(table).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rays of a direction, as the shader finds them.
    fn read_at(table: &[[u32; 2]], direction: Vec3) -> Vec<usize> {
        let square = direction / (direction.x.abs() + direction.y + direction.z.abs());
        let place = Vec2::new(square.x + square.z, square.x - square.z);
        let at = ((place * 0.5 + 0.5) * SIDE as f32).min(Vec2::splat(SIDE as f32 - 1.0));
        let halves = table[UP + at.x as usize + SIDE * at.y as usize];
        let ray = |number: usize| (halves[number / 5] >> (number % 5 * 6) & 63) as usize;
        (0..NEAREST).map(ray).collect()
    }

    // REQ-RND-156, criterion 2
    #[test]
    fn req_rnd_156_every_direction_finds_the_rays_around_it() {
        let table = up_table();
        assert_eq!(table.len(), UP_HEAD);
        let rays = directions();
        for index in 0..4000 {
            let part = (index as f32 + 0.5) / 4000.0;
            let (sine, cosine) = (index as f32 * 2.4).sin_cos();
            let flat = (1.0 - part * part).sqrt();
            let direction = Vec3::new(cosine * flat, part, sine * flat);
            let read = read_at(&table, direction);
            let near = |ray: &usize| rays[*ray].dot(direction);
            let mut all: Vec<usize> = (0..UP).collect();
            all.sort_by(|a, b| near(b).total_cmp(&near(a)));
            // The three that count most are always among them.
            assert!(all[..3].iter().all(|ray| read.contains(ray)), "{direction}");
        }
    }
}
