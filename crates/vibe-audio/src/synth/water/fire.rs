//! The fire's independent noise and click fields share one slow cluster curve.
use super::{uniform, Burst};
use crate::synth::math::pow;
use crate::synth::random::Random;
use crate::synth::weather::{Band, Curve};
use crate::synth::{Filter, FilterMode, Noise, NoiseColour};

pub(crate) struct Fire {
    sides: [Side; 2],
    clusters: Curve,
}

impl Fire {
    pub(crate) fn new(seed: u64, rate: u32) -> Self {
        let mut random = Random::new(seed);
        Self {
            clusters: Curve::new(random.next_u64(), rate, 0.8, 2),
            sides: std::array::from_fn(|_| Side::new(random.next_u64(), rate)),
        }
    }

    fn events(cluster: f32) -> f32 {
        let cluster = cluster.max(0.0);
        40.0 * (0.08 + 0.92 * cluster * cluster)
    }

    pub(crate) fn frame(&mut self, size: f32) -> [f32; 2] {
        let events = Self::events(self.clusters.next());
        self.sides
            .each_mut()
            .map(|side| side.sample(events) * size * 0.22)
    }
}

struct Side {
    random: Random,
    rate: u32,
    flicker: Curve,
    lapping: Curve,
    roar: Band,
    lap: Noise,
    lap_filter: Filter,
    hiss: Noise,
    hiss_filter: Filter,
    clicks: Vec<Burst>,
}

impl Side {
    fn new(seed: u64, rate: u32) -> Self {
        let mut random = Random::new(seed);
        Self {
            rate,
            flicker: Curve::new(random.next_u64(), rate, 3.0, 2),
            lapping: Curve::new(random.next_u64(), rate, 7.0, 1),
            roar: Band::new(random.next_u64(), rate, NoiseColour::Brown, 70.0, 380.0),
            lap: Noise::new(NoiseColour::Pink, random.next_u64()),
            lap_filter: Filter::new(FilterMode::BandPass, 750.0, 0.375, rate),
            hiss: Noise::new(NoiseColour::White, random.next_u64()),
            hiss_filter: Filter::new(FilterMode::BandPass, 3500.0, 0.4444, rate),
            clicks: Vec::with_capacity(32),
            random,
        }
    }

    fn layers(&mut self) -> [f32; 3] {
        let flicker = self.flicker.next();
        let lap = self.lapping.next().max(0.0);
        [
            0.3 * (0.65 + 0.35 * flicker) * self.roar.next(),
            0.35 * lap * lap * self.lap_filter.process(self.lap.next().expect("noise")),
            0.012
                * (0.8 + 0.2 * flicker)
                * self.hiss_filter.process(self.hiss.next().expect("noise")),
        ]
    }

    fn event(&mut self) -> (bool, usize) {
        let pop = uniform(&mut self.random, 0.0, 1.0) < 0.06;
        let count = [1, 1, 2, 3][(self.random.next_u64() % 4) as usize];
        (pop, count)
    }

    fn crackle(&mut self) {
        let (pop, count) = self.event();
        let size = (pow(uniform(&mut self.random, 0.0001, 1.0), -1.0 / 1.8) - 1.0).min(5.0);
        for _ in 0..count {
            if self.clicks.len() == self.clicks.capacity() {
                break;
            }
            let length = uniform(&mut self.random, 0.0002, 0.0015);
            let centre = if pop {
                uniform(&mut self.random, 400.0, 1100.0)
            } else {
                uniform(&mut self.random, 1500.0, 7000.0)
            };
            let delay = (uniform(&mut self.random, 0.0, 0.005) * self.rate as f32) as u32;
            let q = uniform(&mut self.random, 1.5, 4.0);
            let burst = Burst::new(
                self.random.next_u64(),
                centre,
                length * if pop { 4.0 } else { 1.0 },
                0.2 * size * if pop { 3.0 } else { 1.0 },
                self.rate,
                delay,
            )
            .with_ring(centre, q, self.rate);
            self.clicks.push(burst);
        }
    }

    fn starts(&mut self, events: f32) -> bool {
        uniform(&mut self.random, 0.0, 1.0) < events / self.rate as f32
    }

    fn sample(&mut self, events: f32) -> f32 {
        if self.starts(events) {
            self.crackle();
        }
        let clicks: f32 = self.clicks.iter_mut().map(Burst::sample).sum();
        self.clicks.retain(|click| click.remaining() > 0);
        self.layers().iter().sum::<f32>() + clicks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_audio_029_crackles_cluster() {
        for seed in [1, 2] {
            let mut side = Side::new(seed, 48000);
            let mut counts = [0; 3];
            let mut pops = 0;
            for _ in 0..2000 {
                let (pop, count) = side.event();
                pops += usize::from(pop);
                counts[count - 1] += 1;
            }
            assert!((80..=160).contains(&pops), "{pops}");
            assert!(counts.iter().all(|n| *n > 0));
            for (cluster, expected) in [(0.0, 96.0_f32), (1.0, 1200.0)] {
                let events = Fire::events(cluster);
                let count = (0..30 * 48000).filter(|_| side.starts(events)).count();
                assert!((count as f32 - expected).abs() <= 5.0 * expected.sqrt());
            }
        }
    }

    #[test]
    fn req_audio_029_click_parameters() {
        let mut pops = 0;
        for seed in 1..=200 {
            let mut expected = Side::new(seed, 48000);
            let mut side = Side::new(seed, 48000);
            let (pop, count) = expected.event();
            pops += usize::from(pop);
            let size = (pow(uniform(&mut expected.random, 0.0001, 1.0), -1.0 / 1.8) - 1.0).min(5.0);
            side.crackle();
            assert_eq!(side.clicks.len(), count);
            for click in &side.clicks {
                assert_click(&mut expected.random, click, pop, size);
            }
        }
        assert!(pops > 0 && pops < 200);
    }

    fn assert_click(random: &mut Random, click: &Burst, pop: bool, size: f32) {
        let length = uniform(random, 0.0002, 0.0015);
        let centre = if pop {
            uniform(random, 400.0, 1100.0)
        } else {
            uniform(random, 1500.0, 7000.0)
        };
        let delay = uniform(random, 0.0, 0.005);
        let _q = uniform(random, 1.5, 4.0);
        random.next_u64();
        let wanted = length * if pop { 4.0 } else { 1.0 };
        assert_eq!(click.left, (wanted * 48000.0).round() as u32);
        assert_eq!(click.filter.cutoff(), centre);
        assert_eq!(click.delay, (delay * 48000.0) as u32);
        assert_eq!(click.envelope, 0.2 * size * if pop { 3.0 } else { 1.0 });
    }

    #[test]
    fn req_audio_029_size_and_seed() {
        let mut a = Fire::new(1, 48000);
        let mut b = Fire::new(1, 48000);
        let mut other = Fire::new(2, 48000);
        let mut peak = 0.0_f32;
        let mut differs = false;
        for _ in 0..(12 * 48000) {
            let full = a.frame(1.0);
            let half = b.frame(0.5);
            assert_eq!(half, full.map(|s| s * 0.5));
            differs |= full != other.frame(1.0);
            peak = peak.max(full[0].abs()).max(full[1].abs());
        }
        assert!(differs);
        assert!(peak > 0.0 && peak < 0.89125, "{peak}");
        assert_eq!(b.frame(0.0), [0.0; 2]);
    }
    #[test]
    fn req_audio_029_fire_sides_have_independent_events() {
        let mut fire = Fire::new(1, 48000);
        let mut starts = [Vec::new(), Vec::new()];
        for frame in 0..48000 * 10 {
            let survivors = fire.sides.each_ref().map(|side| {
                side.clicks
                    .iter()
                    .filter(|click| click.remaining() > 1)
                    .count()
            });
            fire.frame(1.0);
            for (index, times) in starts.iter_mut().enumerate() {
                let began = fire.sides[index].clicks.len() > survivors[index];
                times.extend(began.then_some(frame));
            }
        }
        assert!(starts.iter().all(|times| !times.is_empty()));
        assert_ne!(starts[0], starts[1]);
    }
    #[test]
    fn req_audio_029_fire_bands_and_flicker() {
        let mut side = Side::new(1, 48000);
        let mut energy = [0.0_f64; 3];
        let mut roar = Vec::new();
        for _ in 0..12 * 48000 {
            let layers = side.layers();
            roar.push(layers[0]);
            for (sum, sample) in energy.iter_mut().zip(layers) {
                *sum += f64::from(sample) * f64::from(sample);
            }
        }
        assert!(energy.iter().all(|v| *v > 0.0));
        assert!(energy[2] < energy[0], "{energy:?}");
        let mut below = 0.0;
        let mut above = 0.0;
        for (frequency, power) in crate::synth::weather::spectrum::welch(&roar, 48000, 8192) {
            if frequency < 380.0 {
                below += power;
            } else {
                above += power;
            }
        }
        assert!(below > above);
    }

    fn check_peak(seed: u64) {
        let mut fire = Fire::new(seed, 48000);
        let mut peak = 0.0_f32;
        for _ in 0..12 * 48000 {
            for sample in fire.frame(1.0) {
                assert!(sample.is_finite());
                peak = peak.max(sample.abs());
            }
        }
        assert!(peak > 0.0 && peak < 0.89125, "{seed}: {peak}");
    }

    fn peaks(first: u64) {
        for seed in first..first + 2 {
            check_peak(seed);
        }
    }

    fn check_band(mut filter: Filter, wanted: f64) {
        let data: Vec<f32> = (0..8192)
            .map(|i| filter.process(if i == 4096 { 1.0 } else { 0.0 }))
            .collect();
        let spectrum = crate::synth::weather::spectrum::welch(&data, 48000, 8192);
        let (peak, _) = spectrum
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("band");
        assert!((peak / wanted - 1.0).abs() < 0.05, "{peak}");
    }

    #[test]
    fn req_audio_029_lapping_and_hiss_bands() {
        let side = Side::new(1, 48000);
        check_band(side.lap_filter, 750.0);
        check_band(side.hiss_filter, 3500.0);
    }

    macro_rules! pair {
        ($name:ident, $first:literal) => {
            #[test]
            fn $name() {
                peaks($first);
            }
        };
    }

    pair!(fire_seeds_01_02, 1);
    pair!(fire_seeds_03_04, 3);
    pair!(fire_seeds_05_06, 5);
    pair!(fire_seeds_07_08, 7);
    pair!(fire_seeds_09_10, 9);
    pair!(fire_seeds_11_12, 11);
    pair!(fire_seeds_13_14, 13);
    pair!(fire_seeds_15_16, 15);
    pair!(fire_seeds_17_18, 17);
    pair!(fire_seeds_19_20, 19);
}
