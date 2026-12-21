use super::*;

#[test]
fn req_audio_028_drip_intervals_and_bubbles() {
    for rate in [1.0, 10.0 / 7.0, 10.0] {
        let mut drips = Drips::new(1, 48000);
        let mut seconds = 0.0;
        let mut bubbles = 0;
        for _ in 0..1000 {
            assert!((5.0 / 7.0 - 1e-6..=9.0 / 7.0 + 1e-6).contains(&drips.interval));
            let expected = (drips.interval - drips.elapsed) * 48000.0 / f64::from(rate);
            let samples = until_drop(&mut drips, rate);
            assert!((f64::from(samples) - expected).abs() <= 1.0);
            seconds += f64::from(samples) / 48000.0;
            drips.begin_drop();
            let burst = drips.burst.as_ref().expect("splash");
            assert_eq!(burst.remaining(), 144);
            assert!((1500.0..=4000.0).contains(&burst.filter.cutoff()));
            if let Some(bubble) = &drips.bubble {
                bubbles += 1;
                assert!((96..=576).contains(&bubble.delay));
                assert!((0.0025 - 1e-8..=0.0065 + 1e-8).contains(&(3.0 / bubble.frequency)));
                assert!((0.15..=0.6).contains(&bubble.rise));
            }
        }
        assert!((seconds * f64::from(rate) / 1000.0 - 1.0).abs() < 0.03);
        assert!((800..=900).contains(&bubbles), "{bubbles}");
    }
    let mut drips = Drips::new(1, 48000);
    let elapsed = (drips.interval * 24000.0).round() as u32;
    for _ in 0..elapsed {
        assert!(!drips.advance(1.0));
    }
    let left = ((drips.interval - drips.elapsed) * 24000.0).ceil() as u32;
    for _ in 1..left {
        assert!(!drips.advance(2.0));
    }
    assert!(drips.advance(2.0));
}

fn until_drop(drips: &mut Drips, rate: f32) -> u32 {
    for samples in 1..=96000 {
        if drips.advance(rate) {
            return samples;
        }
    }
    panic!("drop was due");
}

#[test]
fn req_audio_028_stream_fields() {
    let mut field = Field::new(1, 48000, false);
    let below = (0..10000).filter(|_| field.radius() < 0.002).count();
    let expected = (1.0 / 0.0008 - 1.0 / 0.002) / (1.0 / 0.0008 - 1.0 / 0.008);
    assert!((below as f32 / 10000.0 - expected).abs() < 0.04);
    let mut half = Stream::new(1, 48000);
    let mut full = Stream::new(1, 48000);
    let h = &mut half.0[0];
    let f = &mut full.0[0];
    // Suppress bubble arrivals to isolate the bed in the actual sample path.
    h.field.rate = u32::MAX;
    f.field.rate = u32::MAX;
    for _ in 0..1000 {
        assert_eq!(h.sample(0.5) * 2.0, f.sample(1.0));
        assert!(h.field.bubbles.is_empty() && f.field.bubbles.is_empty());
    }
}

#[test]
fn req_audio_028_pour_noise_follows_flow() {
    let mut half = Pour::new(1, 48000);
    let mut full = Pour::new(1, 48000);
    // Isolate the filtered noise from the bubble arrivals.
    half.field.rate = u32::MAX;
    full.field.rate = u32::MAX;
    for _ in 0..1000 {
        assert_eq!(half.frame(0.5, 0.5).map(|s| s * 2.0), full.frame(1.0, 0.5));
        assert!(half.field.bubbles.is_empty() && full.field.bubbles.is_empty());
    }
}

#[test]
fn req_audio_028_pour_follows_fill() {
    let mut pour = Pour::new(1, 48000);
    assert_eq!(Pour::frequency(0.0), 343.0);
    assert!((Pour::frequency(1.0) / 2858.0 - 1.0).abs() < 0.02);
    for frame in 0..6 * 48000 {
        let fill = pow((frame as f32 / 288_000.0).max(f32::MIN_POSITIVE), 0.9);
        pour.frame(1.0, fill);
        assert_eq!(pour.resonance.cutoff(), Pour::frequency(fill));
    }
    for _ in 0..2 * 48000 {
        pour.frame(1.0, 1.0);
        assert_eq!(pour.resonance.cutoff(), Pour::frequency(1.0));
    }
    pour.frame(1.0, 0.0);
    assert_eq!(pour.resonance.cutoff(), 343.0);
    for _ in 0..24000 {
        pour.frame(0.0, 0.5);
    }
    assert_eq!(pour.frame(0.0, 1.0), [0.0; 2]);
}

#[test]
fn req_audio_028_bubble_rate_and_radius_distribution() {
    for pouring in [false, true] {
        let mut field = Field::new(1, 48000, pouring);
        let below = (0..10000).filter(|_| field.radius() < 0.002).count();
        let [lo, hi] = field.radius;
        let expected = (pow(0.002, field.exponent) - pow(lo, field.exponent))
            / (pow(hi, field.exponent) - pow(lo, field.exponent));
        assert!((below as f32 / 10000.0 - expected).abs() < 0.04);
        for flow in [0.5, 1.0] {
            check_count(&mut field, pouring, flow);
        }
    }
}

fn check_count(field: &mut Field, pouring: bool, flow: f32) {
    let mut curve = Curve::new(1, 48000, 0.7, 2);
    let mut predicted = 0.0_f64;
    let mut count = 0;
    for _ in 0..20 * 48000 {
        let number = if pouring {
            Pour::events(flow)
        } else {
            StreamSide::events(flow, curve.next())
        };
        predicted += f64::from(number) / 48000.0;
        count += usize::from(field.starts(number));
    }
    assert!((count as f64 - predicted).abs() <= 5.0 * predicted.sqrt());
}

fn peak(seed: u64, kind: usize) -> f32 {
    let (mut drips, mut stream, mut pour) = (
        Drips::new(seed, 48000),
        Stream::new(seed, 48000),
        Pour::new(seed, 48000),
    );
    let mut peak = 0.0_f32;
    for frame in 0..480_000 {
        let samples = match kind {
            0 => drips.frame(10.0),
            1 => stream.frame(1.0),
            _ => pour.frame(
                1.0,
                pow(
                    (frame as f32 / 288_000.0).clamp(f32::MIN_POSITIVE, 1.0),
                    0.9,
                ),
            ),
        };
        assert!(samples.iter().all(|s| s.is_finite()));
        peak = peak.max(samples[0].abs()).max(samples[1].abs());
    }
    peak
}

fn req_audio_028_seed_and_peak(first: u64) {
    for seed in first..first + 2 {
        for kind in 0..3 {
            let value = peak(seed, kind);
            assert!(value > 0.0 && value < 0.89125, "{kind} {seed}: {value}");
        }
    }
}

macro_rules! pair {
    ($name:ident, $first:literal) => {
        #[test]
        fn $name() {
            req_audio_028_seed_and_peak($first);
        }
    };
}

pair!(water_seeds_01_02, 1);
pair!(water_seeds_03_04, 3);
pair!(water_seeds_05_06, 5);
pair!(water_seeds_07_08, 7);
pair!(water_seeds_09_10, 9);
pair!(water_seeds_11_12, 11);
pair!(water_seeds_13_14, 13);
pair!(water_seeds_15_16, 15);
pair!(water_seeds_17_18, 17);
pair!(water_seeds_19_20, 19);

#[test]
fn req_audio_028_stream_fields_mix_three_quarters_and_one_quarter() {
    let mut stream = Stream::new(1, 48000);
    let mut isolated = Stream::new(1, 48000);
    let mut different = false;
    for _ in 0..48000 {
        let [a, b] = &mut isolated.0;
        let (a, b) = (a.sample(1.0), b.sample(1.0));
        different |= a != b;
        assert_eq!(
            stream.frame(1.0),
            [0.75 * a + 0.25 * b, 0.25 * a + 0.75 * b].map(|s| s * 0.07)
        );
    }
    assert!(different);
}

#[test]
fn req_audio_028_pour_resonance_has_the_expected_peak() {
    for fill in [0.0, 1.0] {
        let frequency = Pour::frequency(fill);
        let mut filter = Filter::new(FilterMode::BandPass, frequency, 1.0 - 0.5 / 7.0, 48000);
        let data: Vec<f32> = (0..8192)
            .map(|i| filter.process(if i == 4096 { 1.0 } else { 0.0 }))
            .collect();
        let spectrum = crate::synth::weather::spectrum::welch(&data, 48000, 8192);
        let (peak, _) = spectrum
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("spectrum");
        assert!((peak / f64::from(frequency) - 1.0).abs() < 0.02, "{peak}");
    }
}

#[test]
fn req_audio_028_new_seed_changes_event_times() {
    let a = Drips::new(1, 48000);
    let b = Drips::new(2, 48000);
    assert_ne!(a.interval, b.interval);
    for pouring in [false, true] {
        let mut a = Field::new(1, 48000, pouring);
        let mut b = Field::new(2, 48000, pouring);
        let mut differs = false;
        for _ in 0..48000 {
            differs |= a.starts(900.0) != b.starts(900.0);
        }
        assert!(differs);
    }
}
