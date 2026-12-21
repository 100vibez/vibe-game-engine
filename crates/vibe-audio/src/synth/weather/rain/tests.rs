use super::super::{tests::*, Glide};
use super::*;

const RATES: [f32; 7] = [0., 70., 300., 1000., 2200., 5000., 10000.];

#[test]
fn req_audio_021_drops_come_at_the_rate_and_in_the_shares_of_the_study() {
    for (number, seconds, range) in [(70., 100, 6665..=7335), (2200., 10, 21407..=22593)] {
        let mut drops = Rain::new(1, RATE).drops;
        drops.starts = Some(Vec::with_capacity(*range.end()));
        for _ in 0..seconds * SECOND {
            drops.frame(number);
        }
        let starts = drops.starts.expect("drop log");
        assert!(range.contains(&starts.len()), "{}", starts.len());
        if number == 2200. {
            shares(&starts[..10000]);
        }
    }
}

fn shares(starts: &[(usize, [f32; 2])]) {
    let mut kinds = [0_i32; 3];
    let mut pans = [0; 10];
    for &(kind, [l, r]) in starts {
        assert!((l * l + r * r - 1.).abs() < 1e-6);
        kinds[kind] += 1;
        pans[((r * r * 10.) as usize).min(9)] += 1;
    }
    for (n, target) in kinds.into_iter().zip([6500, 2500, 1000]) {
        assert!((n - target).abs() <= 150, "{kinds:?}");
    }
    assert!(pans.iter().all(|n| (850..=1150).contains(n)));
}

#[test]
fn req_audio_021_the_gains_of_the_bed_and_the_rumble_follow_the_drops() {
    let mut rain = Rain::new(1, RATE);
    let mut glide = Glide::new(RATE);
    for n in RATES.into_iter().chain([0., 400., 600., 400.]) {
        glide.set(n, 10000.);
        for _ in 0..SECOND / 10 {
            let old = rain.rumble;
            rain.gains(glide.advance());
            assert!((rain.rumble - old).abs() <= 0.8 * rain.bed / 240. + 1e-8);
        }
        let bed = 0.012 * (n / 70.).powf(0.584);
        let target = if n > 500. { 0.8 * bed } else { 0. };
        assert!((rain.bed - bed).abs() <= 0.01 * bed);
        assert!(
            (rain.rumble - target).abs() <= 0.01 * target,
            "{n}: {}",
            rain.rumble
        );
    }
}

#[test]
fn req_audio_021_the_bed_and_the_rumble_keep_their_bands() {
    let mut rain = Rain::new(1, RATE);
    let bed: Vec<_> = (0..10 * SECOND).map(|_| rain.beds[0].next()).collect();
    let rumble: Vec<_> = (0..10 * SECOND).map(|_| rain.low.next()).collect();
    assert!(band(&bed, 400., 9000.) >= 0.8);
    assert!(band(&rumble, 20., 250.) >= 0.8);
}

seed_pairs!(req_audio_021_more_drops_give_more_energy_and_none_is_silence);
fn req_audio_021_more_drops_give_more_energy_and_none_is_silence(seed: u64) {
    // Includes criterion 8 on the same samples as criterion 4.
    let mut previous = -1.;
    for number in RATES {
        let mut rain = Rain::new(seed, RATE);
        let (rms, peak) = measure(|| rain.frame(number));
        assert!(rms > previous && (number != 0. || rms == 0.));
        assert!(peak <= 10_f32.powf(-0.05), "{seed} {number} {peak}");
        previous = rms;
    }
}

#[test]
fn req_audio_021_the_two_sides_are_different_noise() {
    let mut rain = Rain::new(1, RATE);
    assert!(stereo(|| [rain.beds[0].next(), rain.beds[1].next()]).abs() <= 0.1);
    for seed in 1..=20 {
        let mut rain = Rain::new(seed, RATE);
        assert!(stereo(|| rain.frame(2200.)) < 0.9);
    }
}

#[test]
fn req_audio_021_the_same_seed_and_values_give_the_same_samples() {
    let stream = |seed| {
        let mut rain = Rain::new(seed, RATE);
        (0..4096)
            .map(|_| rain.frame(2200.).map(f32::to_bits))
            .collect::<Vec<_>>()
    };
    assert_eq!(stream(1), stream(1));
    assert_ne!(stream(1), stream(2));
}
