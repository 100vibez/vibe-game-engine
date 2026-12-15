//! Each parameter of a description changes the sound as it says: measured on the samples.

use super::{peak, tone, RATE};
use crate::{SoundDescription, Variation, Vibrato, Wave};

/// The samples from `from` to `to` seconds.
fn part(samples: &[f32], from: f32, to: f32) -> &[f32] {
    let at = |seconds: f32| ((seconds * RATE as f32) as usize).min(samples.len());
    &samples[at(from)..at(to)]
}

/// The frequency of a tone from its rising zero crossings, placed between two samples.
fn frequency(samples: &[f32]) -> f32 {
    let crossings: Vec<f32> = samples
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(i, pair)| i as f32 + pair[0] / (pair[0] - pair[1]))
        .collect();
    let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
    (crossings.len() - 1) as f32 / (last - first) * RATE as f32
}

fn close(measured: f32, wanted: f32, share: f32) -> bool {
    (measured - wanted).abs() <= wanted * share
}

/// How much a sound changes from one sample to the next: high for bright sounds.
fn roughness(samples: &[f32]) -> f32 {
    let sum: f32 = samples.windows(2).map(|p| (p[1] - p[0]).powi(2)).sum();
    (sum / samples.len() as f32).sqrt()
}

/// The share of the samples above 0.
fn share_high(samples: &[f32]) -> f32 {
    samples.iter().filter(|s| **s > 0.0).count() as f32 / samples.len() as f32
}

#[test]
fn req_audio_009_the_pitch_is_heard_at_its_frequency() {
    for pitch in [55.0, 440.0, 3_000.0] {
        let samples = tone(Wave::Sine, pitch, 0.5).render(1, RATE);
        let measured = frequency(part(&samples, 0.1, 0.4));
        assert!(close(measured, pitch, 0.001), "{pitch}: {measured}");
    }
}

#[test]
fn req_audio_009_the_slide_reaches_its_pitch() {
    for slide in [1.0, -2.0] {
        let mut description = tone(Wave::Sine, 800.0, 1.0);
        description.slide = slide;
        let samples = description.render(1, RATE);
        for at in [0.25_f32, 0.5, 0.9] {
            let measured = frequency(part(&samples, at - 0.01, at + 0.01));
            let wanted = 800.0 * (slide * at).exp2();
            assert!(close(measured, wanted, 0.01), "{slide} at {at}: {measured}");
        }
    }
}

#[test]
fn req_audio_009_the_jump_changes_the_pitch_at_its_time() {
    let mut description = tone(Wave::Sine, 300.0, 0.5);
    description.jump = 1.5;
    description.jump_time = 0.2;
    let samples = description.render(1, RATE);
    assert!(close(frequency(part(&samples, 0.05, 0.195)), 300.0, 0.002));
    assert!(close(frequency(part(&samples, 0.205, 0.45)), 450.0, 0.002));
}

#[test]
fn req_audio_009_the_repeat_starts_the_pitch_and_the_jump_again() {
    let mut description = tone(Wave::Sine, 400.0, 0.8);
    description.slide = 2.0;
    description.jump = 2.0;
    description.jump_time = 0.1;
    description.repeat = Some(0.25);
    let samples = description.render(1, RATE);
    for start in [0.0, 0.25, 0.5] {
        let before = frequency(part(&samples, start + 0.01, start + 0.04));
        let after = frequency(part(&samples, start + 0.11, start + 0.14));
        assert!(
            close(before, 400.0 * (2.0_f32 * 0.025).exp2(), 0.02),
            "{start}: {before}"
        );
        assert!(
            close(after, 800.0 * (2.0_f32 * 0.125).exp2(), 0.02),
            "{start}: {after}"
        );
    }
}

#[test]
fn req_audio_009_the_vibrato_bends_the_pitch_by_its_depth() {
    let mut description = tone(Wave::Sine, 440.0, 1.0);
    description.vibrato = Vibrato {
        depth: 1.0,
        rate: 4.0,
    };
    let samples = description.render(1, RATE);
    // At the top of the bend (1/16 s) and at its bottom (3/16 s).
    let top = frequency(part(&samples, 0.0625 - 0.004, 0.0625 + 0.004));
    let bottom = frequency(part(&samples, 0.1875 - 0.004, 0.1875 + 0.004));
    assert!(close(top, 440.0 * (1.0_f32 / 12.0).exp2(), 0.005), "{top}");
    assert!(
        close(bottom, 440.0 * (-1.0_f32 / 12.0).exp2(), 0.005),
        "{bottom}"
    );
}

#[test]
fn req_audio_009_the_duty_and_its_slide_set_the_share_of_a_square_that_is_high() {
    let mut description = tone(Wave::Square, 100.0, 1.0);
    description.duty = 0.25;
    let samples = description.render(1, RATE);
    assert!(close(share_high(part(&samples, 0.1, 0.9)), 0.25, 0.02));
    description.duty_slide = 0.5;
    let samples = description.render(1, RATE);
    assert!(close(share_high(part(&samples, 0.1, 0.2)), 0.325, 0.04));
    assert!(close(share_high(part(&samples, 0.8, 0.9)), 0.675, 0.04));
}

#[test]
fn req_audio_009_each_wave_has_its_form() {
    let render = |wave| tone(wave, 100.0, 0.5).render(1, RATE);
    let middle = |samples: &[f32]| part(samples, 0.1, 0.4).to_vec();
    let mean_size = |s: &[f32]| s.iter().map(|v| v.abs()).sum::<f32>() / s.len() as f32;
    // At a volume of 0.5: a square is nearly always at ±0.5, a triangle and a saw are at
    // 0.25 on average, a sine at 0.5 × 2/π.
    let square = middle(&render(Wave::Square));
    assert!(close(mean_size(&square), 0.5, 0.01));
    let triangle = middle(&render(Wave::Triangle));
    assert!(close(mean_size(&triangle), 0.25, 0.01));
    let sine = middle(&render(Wave::Sine));
    assert!(close(
        mean_size(&sine),
        0.5 * 2.0 / std::f32::consts::PI,
        0.01
    ));
    // A saw rises in every sample but those of its edge, once a period.
    let saw = middle(&render(Wave::Saw));
    let falling = saw.windows(2).filter(|p| p[1] < p[0]).count();
    // The smoothed edge falls over about three samples.
    assert!(
        close(mean_size(&saw), 0.25, 0.01) && falling <= 3 * 30,
        "{falling}"
    );
    assert!(roughness(&square) > 3.0 * roughness(&triangle));
}

#[test]
fn req_audio_009_noise_changes_its_value_once_a_period_of_its_pitch() {
    for pitch in [500.0, 4_000.0] {
        let samples = tone(Wave::Noise, pitch, 1.0).render(1, RATE);
        let held = part(&samples, 0.1, 0.9);
        let changes = held.windows(2).filter(|p| p[1] != p[0]).count() as f32;
        assert!(close(changes, pitch * 0.8, 0.01), "{pitch}: {changes}");
    }
}

#[test]
fn req_audio_009_the_envelope_sets_the_length_and_the_level() {
    let mut description = tone(Wave::Sine, 1_000.0, 0.0);
    description.envelope.attack = 0.01;
    description.envelope.decay = 0.02;
    description.envelope.sustain = 0.4;
    description.envelope.hold = 0.2;
    description.envelope.release = 0.07;
    let samples = description.render(1, RATE);
    assert_eq!(samples.len(), (0.3 * RATE as f32).round() as usize);
    // Full at the end of the attack, the sustain in the hold, half of it in the release.
    assert!(close(peak(part(&samples, 0.009, 0.011)), 0.5, 0.01));
    assert!(close(peak(part(&samples, 0.1, 0.2)), 0.2, 0.01));
    assert!(close(peak(part(&samples, 0.264, 0.266)), 0.1, 0.05));
}

#[test]
fn req_audio_009_the_volume_scales_the_sound() {
    let mut description = tone(Wave::Saw, 220.0, 0.2);
    let loud = peak(&description.render(1, RATE));
    description.volume = 0.125;
    let quiet = peak(&description.render(1, RATE));
    assert!(close(loud / quiet, 4.0, 0.001), "{loud} {quiet}");
}

#[test]
fn req_audio_009_the_filter_takes_away_what_is_above_its_cutoff() {
    let mut description = tone(Wave::Square, 220.0, 0.5);
    let open = roughness(&description.render(1, RATE));
    description.cutoff = Some(600.0);
    let closed = roughness(&description.render(1, RATE));
    // What is left is mostly the fundamental, below the cutoff.
    assert!(closed < 0.25 * open, "{open} {closed}");
}

#[test]
fn req_audio_009_the_cutoff_slides() {
    let mut description = tone(Wave::Noise, 20_000.0, 1.0);
    description.cutoff = Some(8_000.0);
    let still = description.render(1, RATE);
    description.cutoff_slide = -4.0;
    let sliding = description.render(1, RATE);
    let ratio = |s: &[f32]| roughness(part(s, 0.85, 0.95)) / roughness(part(s, 0.05, 0.15));
    assert!(close(ratio(&still), 1.0, 0.1), "{}", ratio(&still));
    assert!(ratio(&sliding) < 0.2, "{}", ratio(&sliding));
}

#[test]
fn req_audio_009_the_resonance_makes_the_cutoff_ring() {
    let mut description = tone(Wave::Sine, 1_000.0, 0.5);
    description.volume = 0.05;
    description.cutoff = Some(1_000.0);
    let flat = peak(part(&description.render(1, RATE), 0.2, 0.4));
    description.resonance = 0.9;
    let ringing = peak(part(&description.render(1, RATE), 0.2, 0.4));
    // At the cutoff the filter has a gain of 1 / (2 - 2 resonance): 0.5, then 5.
    assert!(
        close(flat, 0.025, 0.02) && close(ringing, 0.25, 0.02),
        "{flat} {ringing}"
    );
}

/// The values of `measure` for the seeds 1 to 20.
fn over_seeds(description: &SoundDescription, measure: impl Fn(&[f32]) -> f32) -> Vec<f32> {
    (1..=20)
        .map(|seed| measure(&description.render(seed, RATE)))
        .collect()
}

/// Whether the values differ, and all lie within `low` and `high`.
fn spread_within(values: &[f32], low: f32, high: f32) -> bool {
    let least = values.iter().fold(f32::INFINITY, |a, b| a.min(*b));
    let most = values.iter().fold(0.0_f32, |a, b| a.max(*b));
    least >= low && most <= high && most - least > 0.3 * (high - low)
}

#[test]
fn req_audio_009_the_variation_of_each_value_stays_within_its_range() {
    let mut description = tone(Wave::Sine, 440.0, 0.4);
    let pitch_of = |s: &[f32]| frequency(part(s, 0.05, 0.3));
    assert!(over_seeds(&description, pitch_of)
        .windows(2)
        .all(|p| p[0] == p[1]));
    description.vary.pitch = 2.0;
    let semitones = (2.0_f32 / 12.0).exp2();
    let pitches = over_seeds(&description, pitch_of);
    assert!(
        spread_within(&pitches, 440.0 / semitones - 0.5, 440.0 * semitones + 0.5),
        "{pitches:?}"
    );

    description.vary = Variation {
        slide: 0.5,
        ..Variation::default()
    };
    description.slide = 1.0;
    let late_pitches = over_seeds(&description, |s| frequency(part(s, 0.35, 0.4)));
    let (low, high) = ((0.5_f32 * 0.375).exp2(), (1.5_f32 * 0.375).exp2());
    assert!(
        spread_within(&late_pitches, 440.0 * low * 0.99, 440.0 * high * 1.01),
        "{late_pitches:?}"
    );

    description.vary = Variation {
        length: 0.5,
        ..Variation::default()
    };
    let lengths = over_seeds(&description, |s| s.len() as f32 / RATE as f32);
    assert!(
        spread_within(&lengths, 0.203 - 0.001, 0.603 + 0.001),
        "{lengths:?}"
    );
}

#[test]
fn req_audio_009_the_variation_of_the_cutoff_changes_the_brightness() {
    let mut description = tone(Wave::Saw, 220.0, 0.2);
    description.cutoff = Some(1_000.0);
    let brightness = |s: &[f32]| roughness(part(s, 0.05, 0.2));
    let still = over_seeds(&description, brightness);
    assert!(still.windows(2).all(|p| p[0] == p[1]));
    description.vary.cutoff = 1.0;
    let varied = over_seeds(&description, brightness);
    let (least, most) = varied
        .iter()
        .fold((f32::INFINITY, 0.0_f32), |(a, b), v| (a.min(*v), b.max(*v)));
    // A cutoff up to an octave lower or higher: a factor of up to 2 in brightness each way.
    assert!(least > still[0] / 2.5 && most < still[0] * 2.5 && most > 1.5 * least);
}
