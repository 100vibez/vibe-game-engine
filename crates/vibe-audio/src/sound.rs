//! The two kinds of sound asset: a [`Sound`], decoded whole before it plays, and a
//! [`StreamedSound`], whose file is decoded while it plays (ADR-0027, addition of issue #578).
//!
//! The engine reads and decodes them on its loading threads and keeps them in the asset
//! stores `Assets<Sound>` and `Assets<StreamedSound>`. Both are made from the bytes of a WAV
//! or Ogg Vorbis file; the format is told by the content, not by the name.

use std::fmt;
use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use rodio::{ChannelCount, Decoder, SampleRate, Source};

/// Why the bytes of a file are not a sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundError(String);

impl fmt::Display for SoundError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for SoundError {}

/// A sound decoded whole: its samples, its channels and its rate.
///
/// A source that is not streamed plays one. Decoding is done once, on a loading thread of
/// the engine, so that playing it, and playing it again, costs nothing. Sources that name
/// the same file share one `Sound`.
///
/// ```
/// use vibe_audio::Sound;
///
/// assert!(Sound::decode(b"not a sound".to_vec()).is_err());
/// ```
pub struct Sound {
    pub(crate) samples: Vec<f32>,
    pub(crate) channels: ChannelCount,
    pub(crate) rate: SampleRate,
}

impl Sound {
    /// Decodes the whole of a WAV or Ogg Vorbis file.
    ///
    /// # Errors
    ///
    /// When no decoder knows the bytes, or the file has no samples.
    pub fn decode(bytes: Vec<u8>) -> Result<Self, SoundError> {
        let decoder = Decoder::new(Cursor::new(bytes)).map_err(|err| not_a_sound(&err))?;
        let channels = decoder.channels();
        let rate = decoder.sample_rate();
        let samples: Vec<f32> = decoder.collect();
        if samples.is_empty() {
            return Err(SoundError("the file has no samples".to_owned()));
        }
        Ok(Self {
            samples,
            channels,
            rate,
        })
    }

    /// The number of channels: 1 for mono, 2 for stereo.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels.get()
    }

    /// The frames of the sound in a second.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.rate.get()
    }

    /// The length of the sound.
    #[must_use]
    pub fn duration(&self) -> Duration {
        let frames = self.samples.len() / usize::from(self.channels.get());
        Duration::from_secs_f64(frames as f64 / f64::from(self.rate.get()))
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Sound")
            .field("channels", &self.channels())
            .field("sample_rate", &self.sample_rate())
            .field("duration", &self.duration())
            .finish_non_exhaustive()
    }
}

/// An independent output for listening to one decoded recording outside a game.
/// Dropping it closes the output and stops the recording.
pub struct RecordingOutput {
    output: crate::AudioOutput,
    player: Option<rodio::Player>,
}

impl RecordingOutput {
    /// Opens a silent output. Opening a device may block.
    ///
    /// # Errors
    ///
    /// Returns a reason if output is disabled or could not be opened.
    pub fn open(kind: crate::AudioOutputKind) -> Result<Self, String> {
        let mut output = crate::AudioOutput::default();
        output.open(crate::AudioSettings {
            output: kind,
            ..Default::default()
        });
        if !output.is_open() {
            return Err("Sound output is unavailable.".to_owned());
        }
        Ok(Self {
            output,
            player: None,
        })
    }

    /// Starts at the beginning. While a recording plays, further requests have no effect.
    pub fn play(&mut self, sound: Arc<Sound>) {
        if !self.is_playing() {
            self.player = Some(self.output.play_recording(sound));
        }
    }

    /// Whether the recording has started and still has samples to play.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.player.as_ref().is_some_and(|player| !player.empty())
    }

    /// Reads the next stereo frames on an offline output, or returns None on a device.
    pub fn render(&mut self, frames: usize) -> Option<Vec<[f32; 2]>> {
        self.output.render(frames)
    }
}

/// The bytes of a sound file, which a source that is streamed decodes while it plays.
///
/// The whole file is read into memory on a loading thread of the engine, so no read of a
/// disk or a pack can stop the sound. Opening a decoder on the bytes there finds a file
/// that is not a sound before it is played. Sources that name the same file share the
/// bytes; each decodes them on its own.
///
/// ```
/// use vibe_audio::StreamedSound;
///
/// assert!(StreamedSound::new(b"not a sound".to_vec()).is_err());
/// ```
pub struct StreamedSound {
    pub(crate) bytes: Arc<[u8]>,
    channels: ChannelCount,
    rate: SampleRate,
}

impl StreamedSound {
    /// Keeps the bytes of a WAV or Ogg Vorbis file, after a decoder has read their head.
    ///
    /// # Errors
    ///
    /// When no decoder knows the bytes.
    pub fn new(bytes: Vec<u8>) -> Result<Self, SoundError> {
        let bytes: Arc<[u8]> = bytes.into();
        let decoder = Decoder::new(Cursor::new(bytes.clone())).map_err(|err| not_a_sound(&err))?;
        Ok(Self {
            channels: decoder.channels(),
            rate: decoder.sample_rate(),
            bytes,
        })
    }

    /// The number of channels: 1 for mono, 2 for stereo.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels.get()
    }

    /// The frames of the sound in a second.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.rate.get()
    }

    /// The size of the file in bytes, which the store keeps in memory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the file has no bytes. A file that a decoder accepts never has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl fmt::Debug for StreamedSound {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("StreamedSound")
            .field("channels", &self.channels())
            .field("sample_rate", &self.sample_rate())
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

/// A decoder of the bytes of a file, played once or in a loop.
pub(crate) fn stream(bytes: Arc<[u8]>, looped: bool) -> Result<Box<dyn Source + Send>, SoundError> {
    let bytes = Cursor::new(bytes);
    if looped {
        let decoder = Decoder::new_looped(bytes).map_err(|err| not_a_sound(&err))?;
        return Ok(Box::new(decoder));
    }
    let decoder = Decoder::new(bytes).map_err(|err| not_a_sound(&err))?;
    Ok(Box::new(decoder))
}

fn not_a_sound(err: &dyn fmt::Display) -> SoundError {
    SoundError(format!(
        "it is not a WAV or Ogg Vorbis file that can be read ({err})"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono WAV file of 16-bit samples at 8 kHz.
    fn wav(samples: &[i16]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        for value in [16u32, 1 | (1 << 16), 8_000, 16_000, 2 | (16 << 16)] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn a_decoded_sound_knows_its_channels_rate_and_length() {
        let sound = Sound::decode(wav(&[1_000; 800])).expect("a sound");
        assert_eq!((sound.channels(), sound.sample_rate()), (1, 8_000));
        assert_eq!(sound.duration(), Duration::from_millis(100));
    }

    #[test]
    fn a_streamed_sound_keeps_the_bytes_of_its_file() {
        let file = wav(&[1_000; 800]);
        let sound = StreamedSound::new(file.clone()).expect("a sound");
        assert_eq!(sound.len(), file.len());
        assert_eq!((sound.channels(), sound.sample_rate()), (1, 8_000));
        let samples = stream(sound.bytes.clone(), false).expect("a decoder");
        assert_eq!(samples.count(), 800);
    }

    #[test]
    fn a_file_without_samples_is_not_a_sound() {
        assert!(Sound::decode(wav(&[])).is_err());
    }
}
