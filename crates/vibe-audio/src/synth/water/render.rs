//! Offline listening evidence for REQ-AUDIO-027 through 029.
use super::{Bubble, Drips, Fire, Pour, Stream};
use crate::{Hit, ImpactDescription, ModeShape};
use std::io::Write;
use std::path::Path;

const RATE: u32 = 48000;

fn wav(name: &str, frames: impl Iterator<Item = [f32; 2]>, count: usize) {
    let dir = std::env::var_os("VIBE_WATER_EVIDENCE").expect("set the evidence directory");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("evidence");
    let file = std::fs::File::create(dir.join(format!("{name}.wav"))).expect("WAV");
    let mut out = std::io::BufWriter::new(file);
    let bytes = (count * 4) as u32;
    out.write_all(b"RIFF").expect("header");
    out.write_all(&(36 + bytes).to_le_bytes()).expect("size");
    out.write_all(b"WAVEfmt ").expect("header");
    for n in [16_u32, 1 | (2 << 16), RATE, RATE * 4, 4 | (16 << 16)] {
        out.write_all(&n.to_le_bytes()).expect("format");
    }
    out.write_all(b"data").expect("data");
    out.write_all(&bytes.to_le_bytes()).expect("size");
    for frame in frames {
        for sample in frame {
            assert!(
                sample.is_finite() && sample.abs() <= 1.0,
                "{name}: {sample}"
            );
            out.write_all(&((sample * f32::from(i16::MAX)) as i16).to_le_bytes())
                .expect("sample");
        }
    }
}

#[test]
#[ignore = "writes WAV files for the comparison with the study; run by hand"]
fn req_audio_027_to_029_first_renders() {
    let desc = ImpactDescription {
        modes: ModeShape::Water,
        ..Default::default()
    };
    for speed in [1.0, 3.0] {
        let samples = desc.render(
            Hit {
                speed,
                size: 0.4,
                seed: 1,
            },
            RATE,
        );
        let count = samples.len();
        wav(
            &format!("splash-{speed}"),
            samples.into_iter().map(|s| [s; 2]),
            count,
        );
    }
    let mut bubble = Bubble::new(0.004, 0.25, 0.5, RATE, 0);
    let count = bubble.remaining() as usize;
    wav(
        "bubble-4mm",
        (0..count).map(|_| [bubble.sample(); 2]),
        count,
    );
    continuous();
}

fn continuous() {
    let mut drips = Drips::new(31, RATE);
    let count = 7 * RATE as usize;
    wav(
        "water-drips",
        (0..count).map(|_| drips.frame(10.0 / 7.0)),
        count,
    );
    let mut stream = Stream::new(32, RATE);
    let count = 8 * RATE as usize;
    wav("water-stream", (0..count).map(|_| stream.frame(1.0)), count);
    let mut pour = Pour::new(33, RATE);
    let count = 6 * RATE as usize;
    wav(
        "water-pouring",
        (0..count).map(|i| {
            let seconds = i as f32 / RATE as f32;
            let fill = crate::synth::math::pow((seconds / 6.0).max(f32::MIN_POSITIVE), 0.9);
            pour.frame((seconds / 0.25).min(1.0), fill)
        }),
        count,
    );
    let mut fire = Fire::new(52, RATE);
    let count = 12 * RATE as usize;
    wav("fire", (0..count).map(|_| fire.frame(1.0)), count);
}
