//! Generates the two scalar spatiotemporal blue-noise channels for sized-lamp shadows.
//! rustc -O scripts/generate_shadow_noise.rs -o <disk path>/generate_shadow_noise
//! Run the resulting program with the output path `crates/vibe-renderer/src/rays/shadows/noise.rg8`.
//! Void-and-cluster ranking with the energy of Wolfe et al. (2022): samples interact within
//! a spatial slice or along a temporal column, with toroidal boundaries in all dimensions.
use std::io::Write;

const SIDE: usize = 32;
const FRAMES: usize = 16;
const SIZE: usize = SIDE * SIDE * FRAMES;

struct State {
    occupied: Vec<bool>,
    energy: Vec<f32>,
    kernel: Vec<(isize, isize, isize, f32)>,
}

fn next(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

fn kernel() -> Vec<(isize, isize, isize, f32)> {
    let mut result = Vec::new();
    for y in -5..=5 {
        for x in -5..=5 {
            let energy = (x * x + y * y) as f32 / 4.5;
            result.push((x, y, 0, (-energy).exp()));
        }
    }
    for t in -5..=5 {
        if t != 0 {
            result.push((0, 0, t, (-(t * t) as f32 / 4.5).exp()));
        }
    }
    result
}

impl State {
    fn set(&mut self, place: usize, occupied: bool) {
        assert_ne!(self.occupied[place], occupied);
        self.occupied[place] = occupied;
        let x = (place % SIDE) as isize;
        let y = ((place / SIDE) % SIDE) as isize;
        let t = (place / (SIDE * SIDE)) as isize;
        let sign = if occupied { 1.0 } else { -1.0 };
        for &(dx, dy, dt, weight) in &self.kernel {
            let x = (x + dx).rem_euclid(SIDE as isize) as usize;
            let y = (y + dy).rem_euclid(SIDE as isize) as usize;
            let t = (t + dt).rem_euclid(FRAMES as isize) as usize;
            self.energy[(t * SIDE + y) * SIDE + x] += sign * weight;
        }
    }

    fn extreme(&self, occupied: bool) -> usize {
        let mut best = if occupied {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        let mut place = 0;
        for i in 0..SIZE {
            let energy = self.energy[i];
            if self.occupied[i] == occupied
                && (if occupied {
                    energy > best
                } else {
                    energy < best
                })
            {
                best = energy;
                place = i;
            }
        }
        place
    }

    fn new(mut seed: u32) -> Self {
        let mut state = Self {
            occupied: vec![false; SIZE],
            energy: vec![0.0; SIZE],
            kernel: kernel(),
        };
        let mut order: Vec<_> = (0..SIZE).collect();
        for i in (1..SIZE).rev() {
            order.swap(i, next(&mut seed) as usize % (i + 1));
        }
        for &place in &order[..SIZE / 2] {
            state.set(place, true);
        }
        // Relax the binary prototype. Do not exchange an equally good pair indefinitely.
        for _ in 0..SIZE * 2 {
            let cluster = state.extreme(true);
            state.set(cluster, false);
            let void = state.extreme(false);
            if state.energy[cluster] - state.energy[void] <= 0.00001 {
                state.set(cluster, true);
                break;
            }
            state.set(void, true);
        }
        state
    }
}

fn ranks(seed: u32) -> Vec<u8> {
    let mut state = State::new(seed);
    let prototype = state.occupied.clone();
    let mut rank = vec![0; SIZE];
    for value in (0..SIZE / 2).rev() {
        let cluster = state.extreme(true);
        rank[cluster] = (value * 256 / SIZE) as u8;
        state.set(cluster, false);
    }
    for (place, occupied) in prototype.into_iter().enumerate() {
        if occupied {
            state.set(place, true);
        }
    }
    for value in SIZE / 2..SIZE {
        let void = state.extreme(false);
        rank[void] = (value * 256 / SIZE) as u8;
        state.set(void, true);
    }
    rank
}

fn main() -> std::io::Result<()> {
    let first = ranks(0x9bd5_748a);
    let second = ranks(0x035a_13cf);
    let path = std::env::args_os().nth(1).expect("output path");
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    for (x, y) in first.into_iter().zip(second) {
        file.write_all(&[x, y])?;
    }
    file.flush()
}
