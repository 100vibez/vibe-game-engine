//! How the kept tile was made: the method of Ulichney, "The void-and-cluster method for dither
//! array generation" (Proc. SPIE 1913, 1993), with whole numbers only, so that it gives the same
//! tile on every machine.

use super::super::{texels, PLACES, SIDE};

/// How many places are taken at random before the rest is ordered: a tenth.
const FIRST: usize = PLACES / 10;
/// How much a taken place weighs on a place 0, 1, 2 and more texels away along one axis:
/// 4096 exp(-d² / 4.5), a bell with a spread of 1.5 texels, which the paper found best.
/// Further away it weighs nothing.
const WEIGHTS: [u64; 7] = [4096, 3280, 1684, 554, 117, 16, 1];

/// Which places of the tile are taken, and how much the taken ones weigh on each place.
#[derive(Clone)]
struct Taken {
    taken: Vec<bool>,
    weight: Vec<u64>,
}

impl Taken {
    /// Takes the place `at`, or gives it back.
    fn set(&mut self, at: usize, taken: bool) {
        self.taken[at] = taken;
        let reach = WEIGHTS.len() - 1;
        let (x, y) = (at % SIDE + SIDE - reach, at / SIDE + SIDE - reach);
        let across = 2 * reach + 1;
        for near in 0..across * across {
            let (down, right) = (near / across, near % across);
            let weight = WEIGHTS[down.abs_diff(reach)] * WEIGHTS[right.abs_diff(reach)];
            let place = &mut self.weight[(y + down) % SIDE * SIDE + (x + right) % SIDE];
            *place = if taken {
                *place + weight
            } else {
                *place - weight
            };
        }
    }

    /// The taken place with the most taken places around it.
    fn tightest(&self) -> usize {
        let taken = (0..PLACES).filter(|at| self.taken[*at]);
        // Of equal places the first, so that the tile is always the same.
        let most = taken.max_by_key(|at| (self.weight[*at], PLACES - at));
        most.expect("a place is taken")
    }

    /// The free place with the fewest taken places around it.
    fn emptiest(&self) -> usize {
        let free = (0..PLACES).filter(|at| !self.taken[*at]);
        let least = free.min_by_key(|at| (self.weight[*at], *at));
        least.expect("a place is free")
    }

    /// A tenth of the places, taken at random and then moved, one at a time, out of the
    /// tightest group into the emptiest gap, until the place that was given back is the gap.
    fn spread() -> Self {
        let mut places = Self {
            taken: vec![false; PLACES],
            weight: vec![0; PLACES],
        };
        let mut bits = 0x9E37_79B9_7F4A_7C15_u64;
        let mut count = 0;
        while count < FIRST {
            // A step of the generator of Marsaglia, "Xorshift RNGs" (2003).
            bits ^= bits << 13;
            bits ^= bits >> 7;
            bits ^= bits << 17;
            let at = (bits >> 20) as usize % PLACES;
            if !places.taken[at] {
                places.set(at, true);
                count += 1;
            }
        }
        loop {
            let tightest = places.tightest();
            places.set(tightest, false);
            let emptiest = places.emptiest();
            places.set(emptiest, true);
            if emptiest == tightest {
                return places;
            }
        }
    }
}

/// The number of each place of the tile, from 0 to one less than there are places, each once.
///
/// The first tenth of the numbers goes to places that are spread evenly. Of these, the place
/// in the tightest group has the highest number, then the tightest of the rest, and so on down
/// to 0. Every later number goes to the emptiest gap that is left. For the second half of the
/// numbers the paper looks for the tightest group of free places instead: with weights that
/// add up, that is the same place.
fn order() -> Vec<usize> {
    let mut order = vec![0; PLACES];
    let spread = Taken::spread();
    let mut fewer = spread.clone();
    for number in (0..FIRST).rev() {
        let at = fewer.tightest();
        fewer.set(at, false);
        order[at] = number;
    }
    let mut more = spread;
    for number in FIRST..PLACES {
        let at = more.emptiest();
        more.set(at, true);
        order[at] = number;
    }
    order
}

/// The texels that the method gives: a sixteenth of the places has each value.
fn made() -> Vec<u8> {
    let order = order().into_iter();
    order.map(|rank| (rank * 256 / PLACES) as u8).collect()
}

#[test]
fn req_rnd_108_the_kept_tile_is_the_one_that_the_method_gives() {
    assert!(texels() == made().as_slice());
}
