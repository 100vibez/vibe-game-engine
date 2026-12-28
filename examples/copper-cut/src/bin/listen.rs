//! Writes the sound of the proof run to a file, to listen to it without a drive.
//!
//! `cargo run --release -p copper-cut --bin listen -- <file.wav> [seat]` is heard from behind
//! the car, or with `seat` from the driver's seat.

use copper_cut::sound::run::{proof_run, RATE};

fn main() -> Result<(), String> {
    let mut asked = std::env::args().skip(1);
    let file = asked.next().ok_or("name a file for the sound")?;
    let run = proof_run(asked.next().as_deref() == Some("seat"));
    let bytes = wave(&run.frames);
    std::fs::write(&file, bytes).map_err(|error| format!("{file}: {error}"))?;
    println!("{file}: {} s", run.frames.len() / RATE as usize);
    Ok(())
}

/// The frames as a file of 16-bit samples with two channels.
fn wave(frames: &[[f32; 2]]) -> Vec<u8> {
    let long = (frames.len() * 4) as u32;
    let mut bytes = Vec::with_capacity(44 + frames.len() * 4);
    bytes.extend(b"RIFF");
    bytes.extend((36 + long).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    // Whole numbers, two channels.
    bytes.extend([1, 0, 2, 0]);
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * 4).to_le_bytes());
    // Four bytes for a frame, 16 bits for a sample.
    bytes.extend([4, 0, 16, 0]);
    bytes.extend(b"data");
    bytes.extend(long.to_le_bytes());
    let most = f32::from(i16::MAX);
    let samples = frames.iter().flatten();
    bytes.extend(samples.flat_map(|side| ((side.clamp(-1.0, 1.0) * most) as i16).to_le_bytes()));
    bytes
}
