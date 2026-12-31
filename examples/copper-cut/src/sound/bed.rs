//! The bed of a forest under the drive: a recording that goes round and round. Its end has to
//! lead into its beginning, which is for the file and not for this.

use std::path::Path;
use std::sync::Arc;

/// The frames of a recording.
#[derive(Debug, Clone, PartialEq)]
pub struct Bed {
    frames: Vec<[f32; 2]>,
    rate: f32,
}

impl Bed {
    /// Reads a WAV file of 16 bits with two sides, `level` times as loud.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or is of another kind.
    pub fn read(file: &Path, level: f32) -> Result<Self, String> {
        let bytes = std::fs::read(file).map_err(|error| error.to_string())?;
        Self::of_wave(&bytes, level)
    }

    fn of_wave(bytes: &[u8], level: f32) -> Result<Self, String> {
        let form = chunk(bytes, *b"fmt ").ok_or("no WAV file")?;
        let number = |at: usize| Some(u16::from_le_bytes([*form.get(at)?, *form.get(at + 1)?]));
        if (number(0), number(2), number(14)) != (Some(1), Some(2), Some(16)) {
            return Err("not a WAV file of 16 bits with two sides".to_owned());
        }
        let rate = form[4..8].iter().rev();
        let rate = rate.fold(0_u32, |sum, byte| sum << 8 | u32::from(*byte)) as f32;
        let samples = chunk(bytes, *b"data").ok_or("no samples")?;
        let sample = |a: u8, b: u8| f32::from(i16::from_le_bytes([a, b])) / 32768.0 * level;
        let (frames, _) = samples.as_chunks::<4>();
        let frames = frames.iter();
        let frames: Vec<_> = frames
            .map(|[a, b, c, d]| [sample(*a, *b), sample(*c, *d)])
            .collect();
        if frames.len() < 2 || rate < 1.0 {
            return Err("no samples".to_owned());
        }
        Ok(Self { frames, rate })
    }
}

/// The content of a part of a WAV file.
fn chunk(bytes: &[u8], name: [u8; 4]) -> Option<&[u8]> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12;
    loop {
        let head = bytes.get(at..at + 8)?;
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if head[..4] == name {
            return bytes.get(at + 8..at + 8 + length);
        }
        // Each part begins at an even place.
        at += 8 + length + length % 2;
    }
}

/// A bed as it plays.
#[derive(Debug, Clone)]
pub struct Playing {
    bed: Arc<Bed>,
    /// The frame that is heard, with the part of the way to the next.
    at: f64,
    step: f64,
}

impl Playing {
    /// From the beginning of the recording, for an output of `rate` frames a second.
    pub fn new(bed: Arc<Bed>, rate: f32) -> Self {
        let step = f64::from(bed.rate / rate);
        Self { bed, at: 0.0, step }
    }

    /// The next frame.
    pub fn next(&mut self) -> [f32; 2] {
        let frames = &self.bed.frames;
        let (first, part) = (self.at as usize, self.at.fract() as f32);
        let (now, then) = (frames[first], frames[(first + 1) % frames.len()]);
        self.at = (self.at + self.step) % frames.len() as f64;
        [0, 1].map(|side| now[side] + (then[side] - now[side]) * part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV file with a part before the samples that no one asks for.
    fn wave(rate: u32, sides: u16, samples: &[i16]) -> Vec<u8> {
        let mut form = Vec::new();
        for number in [1, sides] {
            form.extend(number.to_le_bytes());
        }
        form.extend(rate.to_le_bytes());
        form.extend((rate * u32::from(sides) * 2).to_le_bytes());
        form.extend((sides * 2).to_le_bytes());
        form.extend(16_u16.to_le_bytes());
        let samples: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut file = b"RIFF\0\0\0\0WAVE".to_vec();
        for (name, part) in [(b"fmt ", form), (b"LIST", vec![7; 3]), (b"data", samples)] {
            file.extend(name);
            file.extend((part.len() as u32).to_le_bytes());
            file.extend(&part);
            file.extend(vec![0; part.len() % 2]);
        }
        file
    }

    #[test]
    fn a_bed_goes_round_without_a_gap_at_the_rate_of_the_output() {
        let samples = [0, 8192, 16384, 8192, 0, 0, -16384, 0];
        let bed = Bed::of_wave(&wave(24_000, 2, &samples), 0.5).expect("a bed");
        let mut playing = Playing::new(Arc::new(bed), 48_000.0);
        let heard: Vec<[f32; 2]> = (0..9).map(|_| playing.next()).collect();
        let left: Vec<f32> = heard.iter().map(|frame| frame[0]).collect();
        // Between two frames is their middle, and after the last comes the first.
        assert_eq!(
            left,
            [0.0, 0.125, 0.25, 0.125, 0.0, -0.125, -0.25, -0.125, 0.0]
        );
        assert_eq!(heard[0][1], 0.125);
        assert_eq!(heard[8], heard[0]);
    }

    #[test]
    fn a_file_of_another_kind_is_no_bed() {
        let whole = wave(48_000, 2, &[0; 8]);
        for bytes in [
            &b""[..],
            &whole[..40],
            &wave(48_000, 1, &[0; 8]),
            &wave(48_000, 2, &[]),
        ] {
            assert!(Bed::of_wave(bytes, 1.0).is_err());
        }
    }
}
