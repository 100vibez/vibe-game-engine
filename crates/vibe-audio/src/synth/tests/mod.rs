//! Tests of computed sounds that do not depend on one parameter: the same samples for a
//! seed, the envelope without clicks, the limits of the peak, and the fields of a file.
//! The effect of each parameter is in `parameters.rs`.

mod parameters;

use super::EnvelopeLevels;
use crate::{Envelope, SoundDescription, Variation, Vibrato, Wave};

const RATE: u32 = 48_000;

/// A sine at `pitch`, at full level from 2 ms to the end of `seconds`, with nothing else.
fn tone(wave: Wave, pitch: f32, seconds: f32) -> SoundDescription {
    SoundDescription {
        wave,
        pitch,
        envelope: Envelope {
            attack: 0.001,
            decay: 0.001,
            sustain: 1.0,
            hold: seconds,
            release: 0.001,
        },
        volume: 0.5,
        ..SoundDescription::default()
    }
}

/// A description that uses every parameter.
fn everything(wave: Wave) -> SoundDescription {
    SoundDescription {
        wave,
        duty: 0.3,
        duty_slide: -0.4,
        pitch: 330.0,
        slide: 1.5,
        jump: 1.25,
        jump_time: 0.05,
        vibrato: Vibrato {
            depth: 0.3,
            rate: 6.0,
        },
        envelope: Envelope {
            attack: 0.004,
            decay: 0.03,
            sustain: 0.6,
            hold: 0.15,
            release: 0.1,
        },
        cutoff: Some(3000.0),
        cutoff_slide: -1.0,
        resonance: 0.5,
        repeat: Some(0.1),
        volume: 0.5,
        vary: Variation {
            pitch: 1.0,
            slide: 0.2,
            length: 0.2,
            cutoff: 0.5,
        },
    }
}

const WAVES: [Wave; 5] = [
    Wave::Square,
    Wave::Triangle,
    Wave::Saw,
    Wave::Sine,
    Wave::Noise,
];

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| s.abs().max(peak))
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
fn req_audio_009_a_seed_gives_the_same_samples_and_another_seed_others() {
    for wave in WAVES {
        let description = everything(wave);
        let one = description.render(5, RATE);
        assert_eq!(one, description.render(5, RATE), "{wave:?}");
        assert_ne!(one, description.render(6, RATE), "{wave:?}");
    }
    // Without variation and noise the seed changes nothing.
    let plain = tone(Wave::Square, 440.0, 0.1);
    assert_eq!(plain.render(1, RATE), plain.render(2, RATE));
}

/// The samples of a description are fixed: computed with additions and multiplications only,
/// they are the same on every machine, and a change of the voice that changes them shows here.
#[test]
fn req_audio_009_the_samples_of_a_seed_are_the_same_on_every_machine() {
    let hashes: Vec<u64> = WAVES
        .iter()
        .map(|wave| hash(&everything(*wave).render(7, RATE)))
        .collect();
    assert_eq!(hashes, FIXED_HASHES, "{hashes:#x?}");
}

/// The hashes of `everything` with the seed 7 at 48 kHz, for each of [`WAVES`].
const FIXED_HASHES: [u64; 5] = [
    0x969c_a62c_a196_cad1,
    0x22ec_df70_2b34_6413,
    0x2056_c3ba_9d6c_8188,
    0xe9a6_5e67_d484_64b9,
    0xe85d_afda_75d3_f23b,
];

/// Envelopes of every kind, including values out of range and not finite.
fn envelopes() -> Vec<Envelope> {
    let all = |value| Envelope {
        attack: value,
        decay: value,
        sustain: value,
        hold: value,
        release: value,
    };
    vec![
        Envelope::default(),
        all(0.0),
        all(-1.0),
        all(f32::NAN),
        all(f32::INFINITY),
        Envelope {
            sustain: 0.0,
            ..Envelope::default()
        },
        Envelope {
            decay: 0.0,
            sustain: 1.0,
            hold: 0.0,
            ..Envelope::default()
        },
        Envelope {
            attack: 0.3,
            decay: 0.0002,
            sustain: 0.1,
            hold: 0.0,
            release: 0.0004,
        },
    ]
}

#[test]
fn req_audio_009_no_step_of_the_envelope_clicks() {
    for rate in [8_000, 44_100, 48_000, 96_000] {
        // From silence to full in 1 ms at the steepest.
        let steepest_allowed = 1.0 / (0.001 * rate as f32) + 1e-6;
        for envelope in envelopes() {
            let stages = EnvelopeLevels::new(&envelope, rate);
            let levels: Vec<f32> = (0..stages.sample_count())
                .map(|i| stages.level(i))
                .collect();
            let steepest = levels
                .windows(2)
                .fold(0.0_f32, |most, pair| (pair[1] - pair[0]).abs().max(most));
            assert!(
                steepest <= steepest_allowed,
                "{envelope:?} at {rate}: {steepest}"
            );
            assert!(levels.iter().all(|l| (0.0..=1.0).contains(l)));
            assert_eq!(levels.first(), Some(&0.0), "{envelope:?}");
            assert_eq!(levels.last(), Some(&0.0), "{envelope:?}");
        }
    }
}

#[test]
fn req_audio_009_a_sound_starts_and_ends_at_silence() {
    for wave in WAVES {
        for envelope in envelopes() {
            let description = SoundDescription {
                envelope,
                ..everything(wave)
            };
            let samples = description.render(3, RATE);
            assert!(samples.len() > 2 * 48, "{wave:?} {envelope:?}");
            assert_eq!(samples[0], 0.0, "{wave:?} {envelope:?}");
            assert_eq!(samples[samples.len() - 1], 0.0, "{wave:?} {envelope:?}");
        }
    }
}

#[test]
fn req_audio_009_a_sound_without_a_filter_stays_within_its_volume() {
    for wave in WAVES {
        for pitch in [30.0, 440.0, 5_000.0, 21_000.0, 90_000.0] {
            for volume in [0.25, 0.7, 1.0, 3.0] {
                let mut description = tone(wave, pitch, 0.05);
                description.volume = volume;
                description.duty_slide = 30.0;
                let peak = peak(&description.render(1, RATE));
                let largest = volume.min(1.0);
                assert!(
                    peak <= largest * 1.0001,
                    "{wave:?} at {pitch} Hz: {peak} > {largest}"
                );
            }
        }
    }
}

#[test]
fn values_that_are_not_finite_give_finite_samples() {
    let broken = SoundDescription {
        duty: f32::NAN,
        duty_slide: f32::INFINITY,
        pitch: f32::NAN,
        slide: f32::NEG_INFINITY,
        jump: f32::NAN,
        jump_time: f32::NAN,
        vibrato: Vibrato {
            depth: f32::INFINITY,
            rate: f32::NAN,
        },
        cutoff: Some(f32::NAN),
        cutoff_slide: f32::INFINITY,
        resonance: f32::NAN,
        repeat: Some(f32::INFINITY),
        volume: f32::NAN,
        vary: Variation {
            pitch: f32::NAN,
            slide: f32::INFINITY,
            length: f32::NAN,
            cutoff: f32::NAN,
        },
        ..SoundDescription::default()
    };
    for wave in WAVES {
        let samples = SoundDescription { wave, ..broken }.render(1, RATE);
        assert!(!samples.is_empty() && samples.iter().all(|s| s.is_finite()));
    }
    assert!(!SoundDescription::default().render(1, 0).is_empty());
}

#[test]
fn req_audio_009_every_field_has_a_default_and_unknown_fields_fail() {
    let empty: SoundDescription = serde_json::from_str("{}").expect("an empty description");
    assert_eq!(empty, SoundDescription::default());
    let some: SoundDescription = serde_json::from_str(
        r#"{ "wave": "noise", "cutoff": 900, "envelope": { "hold": 0.3 }, "vary": { "pitch": 2 } }"#,
    )
    .expect("a description with some fields");
    assert_eq!(some.wave, Wave::Noise);
    assert_eq!(some.cutoff, Some(900.0));
    assert_eq!(some.envelope.hold, 0.3);
    assert_eq!(some.envelope.attack, Envelope::default().attack);
    assert_eq!(some.vary.pitch, 2.0);
    assert_eq!(some.pitch, 440.0);
    for wrong in [
        r#"{ "pich": 3 }"#,
        r#"{ "envelope": { "sustian": 1 } }"#,
        r#"{ "wave": "pulse" }"#,
    ] {
        assert!(
            serde_json::from_str::<SoundDescription>(wrong).is_err(),
            "{wrong}"
        );
    }
    let all = everything(Wave::Saw);
    let text = serde_json::to_string(&all).expect("written");
    assert_eq!(
        serde_json::from_str::<SoundDescription>(&text).ok(),
        Some(all)
    );
}

// REQ-AUDIO-011, criterion 1
#[test]
fn req_audio_011_a_vsound_file_names_only_what_it_changes() {
    // Whole numbers are numbers too.
    let text = "wave = 'noise'\ncutoff = 900\n\n[envelope]\nhold = 0.3\n\n[vary]\npitch = 2\n";
    let some = SoundDescription::parse(text).expect("a description");
    assert_eq!(some.wave, Wave::Noise);
    assert_eq!(some.cutoff, Some(900.0));
    assert_eq!(some.envelope.hold, 0.3);
    assert_eq!(some.envelope.attack, Envelope::default().attack);
    assert_eq!(some.vary.pitch, 2.0);
    assert_eq!(some.pitch, 440.0);
    assert_eq!(SoundDescription::parse(""), Ok(SoundDescription::default()));
}

// REQ-AUDIO-011, criterion 1
#[test]
fn req_audio_011_a_wrong_vsound_file_fails_with_its_line() {
    for (text, line, words) in [
        ("wave = 'square'\npich = 300.0\n", 2, "unknown field"),
        ("wave = 'pulse'\n", 1, "unknown variant"),
        (
            "pitch = 220.0\n\n[envelope]\nhold = 'long'\n",
            4,
            "invalid type",
        ),
        ("[vary\n", 1, ""),
    ] {
        let error = SoundDescription::parse(text).expect_err(text);
        assert_eq!(error.line(), line, "{text}: {error}");
        assert!(error.to_string().contains(words), "{text}: {error}");
    }
}
