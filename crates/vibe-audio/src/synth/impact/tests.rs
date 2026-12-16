//! Tests of impacts (REQ-AUDIO-010): the same samples for a hit, the force, the size, the
//! point struck, the tuning, the end, and values out of range.

use super::description::{Hit, ImpactBody, ImpactClick, ImpactDescription, ModeShape};
use super::modes::modes;
use super::voice::ImpactVoice;
use crate::synth::filter::{Filter, FilterMode};
use crate::synth::random::Random;

const RATE: u32 = 48_000;

const SHAPES: [ModeShape; 4] = [
    ModeShape::Plate,
    ModeShape::Bar,
    ModeShape::Shell,
    ModeShape::Random,
];

/// A description of `shape` that uses every field.
fn everything(modes: ModeShape) -> ImpactDescription {
    ImpactDescription {
        modes,
        fundamental: 300.0,
        size: 0.3,
        count: 24,
        top: 12_000.0,
        aspect: 1.5,
        stiffness_ratio: 0.6,
        damping: 25.0,
        internal_friction: 0.004,
        rolloff: 1.5,
        twins: 0.004,
        contact: 0.000_3,
        detune: 0.2,
        volume: 0.8,
        click: ImpactClick {
            level: 0.4,
            frequency: 3_000.0,
            length: 0.003,
        },
        body: Some(ImpactBody {
            frequency: 120.0,
            damping: 40.0,
            level: 0.5,
        }),
    }
}

/// One mode at 1 kHz that rings long, without a click and without detuning.
fn one_mode() -> ImpactDescription {
    ImpactDescription {
        fundamental: 1_000.0,
        count: 1,
        damping: 2.0,
        internal_friction: 0.0,
        detune: 0.0,
        click: ImpactClick {
            level: 0.0,
            ..ImpactClick::default()
        },
        ..ImpactDescription::default()
    }
}

fn hit(speed: f32, size: f32, seed: u64) -> Hit {
    Hit { speed, size, seed }
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| s.abs().max(peak))
}

fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|s| s * s).sum()
}

/// The share of the energy above 2 kHz, through a high-pass filter of 12 dB an octave.
fn share_above_2k(samples: &[f32]) -> f32 {
    let mut high = Filter::new(FilterMode::HighPass, 2_000.0, 0.0, RATE);
    let above: Vec<f32> = samples.iter().map(|s| high.process(*s)).collect();
    energy(&above) / energy(samples)
}

/// The frequency of a sound of one mode, from its crossings upwards over its first `seconds`.
fn frequency(samples: &[f32], seconds: f32) -> f32 {
    let end = (seconds * RATE as f32) as usize;
    let ups: Vec<usize> = samples[..end]
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, _)| i)
        .collect();
    let (first, last) = (ups[0], ups[ups.len() - 1]);
    (ups.len() - 1) as f32 * RATE as f32 / (last - first) as f32
}

/// FNV-1a over the bits of the samples.
fn hash(samples: &[f32]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in samples.iter().flat_map(|s| s.to_bits().to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[test]
fn req_audio_010_a_hit_gives_the_same_samples_and_another_seed_others() {
    for shape in SHAPES {
        let description = everything(shape);
        let one = description.render(hit(2.0, 0.3, 5), RATE);
        assert_eq!(one, description.render(hit(2.0, 0.3, 5), RATE), "{shape:?}");
        for other in [hit(2.0, 0.3, 6), hit(2.1, 0.3, 5), hit(2.0, 0.31, 5)] {
            assert_ne!(one, description.render(other, RATE), "{shape:?}");
        }
    }
}

#[test]
fn req_audio_010_the_samples_of_a_hit_are_the_same_on_every_machine() {
    let hashes: Vec<u64> = SHAPES
        .iter()
        .map(|shape| hash(&everything(*shape).render(hit(3.0, 0.45, 7), RATE)))
        .collect();
    assert_eq!(hashes, FIXED_HASHES, "{hashes:#x?}");
}

/// The hashes of `everything` hit at 3 m/s, 0.45 m, the seed 7, at 48 kHz, for each of
/// [`SHAPES`].
const FIXED_HASHES: [u64; 4] = [
    0x88df_24c6_e2b3_3096,
    0x9165_d480_9ca3_8cfd,
    0x5902_eaf0_9012_b779,
    0x7ef2_84cd_956b_df44,
];

#[test]
fn req_audio_010_a_harder_hit_is_louder_and_brighter() {
    for shape in SHAPES {
        let description = everything(shape);
        let hits: Vec<Vec<f32>> = [0.6, 2.0, 6.0]
            .iter()
            .map(|speed| description.render(hit(*speed, 0.3, 9), RATE))
            .collect();
        for pair in hits.windows(2) {
            let (soft, hard) = (&pair[0], &pair[1]);
            assert!(peak(hard) > 2.0 * peak(soft), "{shape:?}");
            assert!(energy(hard) > 4.0 * energy(soft), "{shape:?}");
            let (soft_high, hard_high) = (share_above_2k(soft), share_above_2k(hard));
            assert!(
                hard_high > 1.05 * soft_high,
                "{shape:?}: {soft_high} {hard_high}"
            );
        }
    }
}

#[test]
fn req_audio_010_the_level_follows_the_speed_to_the_power_0_85() {
    // A contact so short that it excites the mode as much at every speed.
    let description = ImpactDescription {
        contact: 0.000_01,
        ..one_mode()
    };
    let level = |speed: f32| peak(&description.render(hit(speed, 0.4, 1), RATE));
    let ratio = level(4.0) / level(1.0);
    assert!((ratio - 4f32.powf(0.85)).abs() < 0.02 * ratio, "{ratio}");
    assert_eq!(level(40.0), level(15.0));
    assert!(level(0.0) < 1e-20);
}

#[test]
fn req_audio_010_a_hit_ends_when_its_slowest_mode_is_100_db_down() {
    for damping in [3.0, 40.0, 400.0] {
        let description = ImpactDescription {
            damping,
            ..one_mode()
        };
        let samples = description.render(hit(2.0, 0.4, 1), RATE);
        let force = (description.contact * RATE as f32).ceil() as usize;
        let wanted = force + (RATE as f32 * 1e5_f32.ln() / damping) as usize;
        let found = samples.len();
        assert!(found.abs_diff(wanted) <= 1, "{damping}: {found} {wanted}");
        let end = peak(&samples[found - 4..]);
        assert!(end < 1.5e-5 * peak(&samples), "{damping}: {end}");
    }
    for shape in SHAPES {
        let samples = everything(shape).render(hit(6.0, 0.3, 2), RATE);
        let end = peak(&samples[samples.len() - 48..]);
        assert!(end < 1e-4 * peak(&samples), "{shape:?}");
    }
}

#[test]
fn req_audio_010_a_mode_that_the_contact_hardly_excites_is_not_computed() {
    let plate = ImpactDescription {
        count: 128,
        top: 20_000.0,
        ..ImpactDescription::default()
    };
    let voice = |contact: f32| {
        let description = ImpactDescription { contact, ..plate };
        ImpactVoice::new(&description, hit(2.0, 0.4, 3), RATE).modes()
    };
    let (short, long) = (voice(0.000_02), voice(0.004));
    assert!(short > 100, "{short}");
    assert!(long < short / 2, "{long} of {short}");
}

#[test]
fn req_audio_010_a_larger_object_rings_lower() {
    let description = one_mode();
    for (size, wanted) in [(0.4, 1_000.0), (0.8, 500.0), (0.2, 2_000.0)] {
        let found = frequency(&description.render(hit(2.0, size, 1), RATE), 0.5);
        assert!((found - wanted).abs() < 0.005 * wanted, "{size}: {found}");
    }
    // A larger object rings lower in all its modes, and its contact is longer.
    let plate = everything(ModeShape::Plate);
    let small = share_above_2k(&plate.render(hit(2.0, 0.15, 4), RATE));
    let large = share_above_2k(&plate.render(hit(2.0, 0.6, 4), RATE));
    assert!(large < 0.5 * small, "{small} {large}");
}

#[test]
fn req_audio_010_each_hit_is_tuned_a_little_differently_within_its_detune() {
    let description = ImpactDescription {
        detune: 1.0,
        ..one_mode()
    };
    let found: Vec<f32> = (0..40)
        .map(|seed| frequency(&description.render(hit(2.0, 0.4, seed), RATE), 0.5))
        .collect();
    // A semitone up and down, and the small move of each mode on its own.
    let (low, high) = (1_000.0 * 0.943_9 / 1.003, 1_000.0 * 1.059_5 * 1.003);
    assert!(found.iter().all(|f| (low..high).contains(f)), "{found:?}");
    let lowest = found.iter().fold(f32::MAX, |low, f| low.min(*f));
    let highest = found.iter().fold(0.0_f32, |top, f| top.max(*f));
    assert!(highest - lowest > 60.0, "{lowest} {highest}");
}

#[test]
fn req_audio_010_the_point_struck_changes_which_modes_sound() {
    for shape in SHAPES {
        let description = everything(shape).checked();
        let amplitudes = |seed| -> Vec<f32> {
            let (found, _) = modes(&description, 1.0, &mut Random::new(seed), RATE as f32);
            found.iter().take(6).map(|m| m.amplitude.abs()).collect()
        };
        let (one, other) = (amplitudes(1), amplitudes(2));
        let moved = one
            .iter()
            .zip(&other)
            .filter(|(a, b)| (*a - *b).abs() > 0.1 * a.max(**b))
            .count();
        assert!(moved >= 2, "{shape:?}: {one:?} {other:?}");
    }
}

#[test]
fn req_audio_010_twins_and_the_body_add_modes() {
    let plain = ImpactDescription {
        twins: 0.0,
        body: None,
        ..everything(ModeShape::Plate)
    }
    .checked();
    let count = |description: &ImpactDescription| {
        modes(description, 1.0, &mut Random::new(1), RATE as f32)
            .0
            .len()
    };
    let twins = ImpactDescription {
        twins: 0.004,
        ..plain
    };
    let body = ImpactDescription {
        body: Some(ImpactBody::default()),
        ..plain
    };
    assert_eq!(count(&twins), 2 * count(&plain));
    assert_eq!(count(&body), count(&plain) + 1);
    let (found, _) = modes(&body, 2.0, &mut Random::new(1), RATE as f32);
    assert!(found.iter().any(|m| m.freq == 220.0 && m.decay == 50.0));
}

#[test]
fn req_audio_010_values_out_of_range_are_kept_in_range() {
    let wrong = ImpactDescription {
        fundamental: f32::NAN,
        size: -1.0,
        count: 100_000,
        top: f32::INFINITY,
        aspect: 0.0,
        stiffness_ratio: 9.0,
        damping: -5.0,
        internal_friction: f32::NAN,
        rolloff: 1e9,
        twins: 4.0,
        contact: 0.0,
        detune: f32::NEG_INFINITY,
        volume: 7.0,
        click: ImpactClick {
            level: f32::NAN,
            frequency: 1e9,
            length: -1.0,
        },
        body: Some(ImpactBody {
            frequency: 0.0,
            damping: 0.0,
            level: f32::INFINITY,
        }),
        ..ImpactDescription::default()
    };
    for shape in SHAPES {
        let description = ImpactDescription {
            modes: shape,
            ..wrong
        };
        for (speed, size) in [(f32::NAN, f32::NAN), (-3.0, 0.0), (1e9, 1e9), (2.0, 0.4)] {
            let samples = description.render(hit(speed, size, 1), RATE);
            assert!(
                samples.iter().all(|s| s.is_finite() && s.abs() < 1.0),
                "{shape:?}"
            );
            assert!(samples.len() < 60 * RATE as usize, "{shape:?}");
        }
    }
}
