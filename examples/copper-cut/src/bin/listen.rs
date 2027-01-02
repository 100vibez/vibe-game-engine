//! Writes the sound of the proof run to a file, to listen to it without a drive.
//!
//! `cargo run --release -p copper-cut --bin listen -- <file.wav> [seat]` is heard from behind
//! the car, or with `seat` from the driver's seat. With `gutter` the right wheels go through
//! the pools at the edge of the road, which the line of the proof run leaves out.
//!
//! With `COPPER_ROUTE=<pack>` it is the drive of that route to its end instead, step for step
//! the one of its films, so the file lies under a film from its first picture on. After it
//! `keys <keys.json>` is the drive that is played from the keys in that file, frame for frame
//! that of `stills -- <folder> keys`.

use std::path::Path;

use copper_cut::autopilot::LANE;
use copper_cut::route;
use copper_cut::sound::played::run_keys;
use copper_cut::sound::run::{run_along, run_on, GUTTER, RATE};

fn main() -> Result<(), String> {
    let mut asked = std::env::args().skip(1);
    let file = asked.next().ok_or("name a file for the sound")?;
    let asked: Vec<String> = asked.collect();
    let is_asked = |word: &str| asked.iter().any(|asked| asked == word);
    let right = if is_asked("gutter") { GUTTER } else { LANE };
    let keys = asked.iter().skip_while(|word| *word != "keys").nth(1);
    let run = match route::folder() {
        _ if is_asked("keys") => {
            let keys = keys.ok_or("name the file of the keys")?;
            run_keys(Path::new(keys), is_asked("seat"))?
        }
        Some(pack) => run_on(&route::read(&pack)?, &pack, is_asked("seat"))?,
        None => run_along(right, is_asked("seat")),
    };
    let bytes = wave(&run.frames);
    std::fs::write(&file, bytes).map_err(|error| format!("{file}: {error}"))?;
    println!("{file}: {:.2} s", run.frames.len() as f32 / RATE as f32);
    let slid = run.slides.iter().filter(|slide| **slide > 0.05).count();
    if let Some(last) = run.stations.last().filter(|_| !run.slides.is_empty()) {
        println!(
            "to {last:.1} m in {} steps, the tyres slid in {slid}",
            run.slides.len()
        );
    }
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
