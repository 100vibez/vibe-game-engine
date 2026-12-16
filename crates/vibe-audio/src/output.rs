//! The sound output of the engine: the device or an offline mixer, and the voices that play.

use std::collections::{HashMap, HashSet};
use std::num::NonZero;
use std::sync::{Arc, Mutex};

use rodio::cpal::BufferSize;
use rodio::mixer::{Mixer, MixerSource};
use rodio::{DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, Player, SampleRate, Source};
use vibe_core::ecs::Entity;

use crate::components::AudioSource;
use crate::computed::Computed;
use crate::sounds::Play;
use crate::synth::random::Random;
use crate::systems::speed_of;
use crate::voice::{Controls, Voice, STEREO};

/// The seed of the generator of the seeds of the plays: the same for every run, so that the
/// same input in the same order gives the same sounds.
const SEEDS: u64 = 0x5EED_5EED_5EED_5EED;

/// Where the engine sends its sounds. The game chooses it with [`AudioSettings`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioOutputKind {
    /// The default sound device of the system. Without one, nothing is played, and the log
    /// says so once. The default.
    #[default]
    Device,
    /// A mixer that no device reads: the program takes the mixed samples with
    /// [`AudioOutput::render`]. For tests, and for writing sound to a file.
    Offline {
        /// The samples per second of the mix.
        sample_rate: u32,
    },
    /// No output: nothing is played, as on a machine without a sound device.
    Off,
}

/// The frames of the buffer of the sound device by default: 512 on Linux and macOS, 1024 on
/// Windows and other systems (ADR-0122).
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub const DEFAULT_DEVICE_BUFFER: u32 = 512;
/// The frames of the buffer of the sound device by default: 512 on Linux and macOS, 1024 on
/// Windows and other systems (ADR-0122).
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub const DEFAULT_DEVICE_BUFFER: u32 = 1024;

/// The size of the buffer that the sound device asks the engine to fill each time.
///
/// A sound is heard some buffers after the frame that starts it: the driver keeps about
/// three of them queued. A smaller buffer is heard sooner, and leaves the device thread less
/// time when the machine is busy; when it is too small, the sound has gaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceBuffer {
    /// This many frames, [`DEFAULT_DEVICE_BUFFER`] by default. A size that the device does
    /// not take gives the size that the system chooses, and the log says so once.
    Frames(u32),
    /// The size that the system chooses for the device.
    System,
}

impl Default for DeviceBuffer {
    fn default() -> Self {
        Self::Frames(DEFAULT_DEVICE_BUFFER)
    }
}

/// The settings of the sound output. A game that wants another than the default inserts it
/// as a resource before the first sound appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioSettings {
    /// Where the sounds go.
    pub output: AudioOutputKind,
    /// The buffer of the sound device, for the output `Device`.
    pub device_buffer: DeviceBuffer,
}
vibe_core::resource!(AudioSettings);

/// The state of the sound output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputStatus {
    /// Not opened yet: the output is opened when the first [`AudioSource`] appears.
    NotOpen,
    /// The sounds go to the sound device.
    Device,
    /// The sounds go to an offline mixer.
    Offline,
    /// There is no output, by the settings or because there is no device. Nothing plays.
    None,
}

/// The mixer of an open output.
enum Mixing {
    /// The device reads the mixer. Closing the device stops it, so it is kept.
    Device(MixerDeviceSink),
    /// The program reads the mixer at a rate.
    Offline(Mixer, Mutex<MixerSource>, SampleRate),
}

impl Mixing {
    fn mixer(&self) -> &Mixer {
        match self {
            Self::Device(device) => device.mixer(),
            Self::Offline(mixer, ..) => mixer,
        }
    }

    /// The samples per second of the mix.
    fn rate(&self) -> SampleRate {
        match self {
            Self::Device(device) => device.config().sample_rate(),
            Self::Offline(.., rate) => *rate,
        }
    }
}

/// One playing sound of an entity.
pub(crate) struct Playing {
    pub player: Player,
    pub controls: Arc<Controls>,
}

/// The sound output and the sounds that play. The engine keeps it as a resource.
///
/// A game reads from it whether the sound of an entity plays, and an offline output gives
/// its mixed samples.
pub struct AudioOutput {
    status: OutputStatus,
    mixing: Option<Mixing>,
    pub(crate) voices: HashMap<Entity, Playing>,
    /// The entities whose sound was asked to play and is not loaded yet, each with whether
    /// the game paused it while it waited.
    pub(crate) waiting: HashMap<Entity, bool>,
    /// The sounds that cannot be played and were said in the log, by name.
    pub(crate) unplayable: HashSet<String>,
    /// The things that were said once in the log.
    pub(crate) said: Said,
    /// Draws the seed of each play of a computed sound.
    seeds: Random,
}
vibe_core::resource!(AudioOutput);

/// What the engine says once in the log.
#[derive(Default)]
pub(crate) struct Said {
    pub no_output: bool,
    pub no_listener: bool,
    pub listeners: bool,
    pub no_stores: bool,
}

impl Default for AudioOutput {
    fn default() -> Self {
        Self {
            status: OutputStatus::NotOpen,
            mixing: None,
            voices: HashMap::new(),
            waiting: HashMap::new(),
            unplayable: HashSet::new(),
            said: Said::default(),
            seeds: Random::new(SEEDS),
        }
    }
}

impl AudioOutput {
    /// The state of the output.
    #[must_use]
    pub fn status(&self) -> OutputStatus {
        self.status
    }

    /// Whether the sound of an entity plays: it was started, is not paused, and has not
    /// ended. Without an output nothing plays.
    #[must_use]
    pub fn is_playing(&self, entity: Entity) -> bool {
        self.voices
            .get(&entity)
            .is_some_and(|voice| !voice.player.empty() && !voice.player.is_paused())
    }

    /// The number of sounds that play or are paused.
    #[must_use]
    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// Whether the sound of an entity was asked to play and waits for its sound to be
    /// loaded. It starts, from its beginning, in the frame in which the sound is loaded.
    #[must_use]
    pub fn is_waiting(&self, entity: Entity) -> bool {
        self.waiting.contains_key(&entity)
    }

    /// The next `frames` frames of an offline output, as pairs of a left and a right sample.
    /// `None` for another output.
    pub fn render(&mut self, frames: usize) -> Option<Vec<[f32; 2]>> {
        let Some(Mixing::Offline(_, source, _)) = &self.mixing else {
            return None;
        };
        let mut source = source.lock().ok()?;
        // The mixer gives nothing while it has no sound; that is silence.
        let mut next = || source.next().unwrap_or(0.0);
        Some((0..frames).map(|_| [next(), next()]).collect())
    }

    /// Opens the output of the settings, once. Says once in the log when there is none.
    pub(crate) fn open(&mut self, settings: AudioSettings) {
        if self.status != OutputStatus::NotOpen {
            return;
        }
        let (status, mixing) = match settings.output {
            AudioOutputKind::Device => open_device(buffer_size(settings.device_buffer)),
            AudioOutputKind::Offline { sample_rate } => offline(sample_rate),
            AudioOutputKind::Off => (OutputStatus::None, Err("the settings ask for none".into())),
        };
        self.status = status;
        match mixing {
            Ok(mixing) => self.mixing = Some(mixing),
            Err(reason) => self.say_no_output(&reason),
        }
    }

    fn say_no_output(&mut self, reason: &str) {
        if !std::mem::replace(&mut self.said.no_output, true) {
            log::warn!("No sound is played: there is no sound output ({reason})");
        }
    }

    /// Starts what a source plays for an entity, or holds it paused. A sound of the entity
    /// that plays is stopped. A computed sound gets the seed of the source, or the next seed
    /// of the output.
    pub(crate) fn start(
        &mut self,
        entity: Entity,
        source: &AudioSource,
        (play, paused): (Play, bool),
        gains: (f32, f32),
    ) {
        self.stop(entity);
        let Some(mixing) = &self.mixing else {
            return;
        };
        let samples: Box<dyn Source + Send> = match play {
            Play::File(samples) => samples,
            Play::Computed(description) => {
                let seed = source.seed.unwrap_or_else(|| self.seeds.next_u64());
                let rate = mixing.rate();
                Box::new(Computed::new(description, seed, rate, source.looped))
            }
        };
        let controls = Arc::new(Controls::new(gains, speed_of(source.pitch)));
        let voice = Voice::new(samples, source.spatial, controls.clone());
        // The voice goes into the queue of the player before the queue goes to the mixer:
        // the mixer reads the channels and the rate of the queue when it gets it.
        let (player, queue) = Player::new();
        if paused {
            player.pause();
        }
        player.append(voice);
        mixing.mixer().add(queue);
        self.voices.insert(entity, Playing { player, controls });
    }

    /// Stops the sound of an entity, or forgets that it waits to play.
    pub(crate) fn stop(&mut self, entity: Entity) {
        self.waiting.remove(&entity);
        if let Some(voice) = self.voices.remove(&entity) {
            voice.player.stop();
        }
    }

    /// Whether sounds can be played.
    pub(crate) fn is_open(&self) -> bool {
        self.mixing.is_some()
    }
}

/// The buffer size that the device is asked for. A buffer of no frames is the size that the
/// system chooses.
fn buffer_size(buffer: DeviceBuffer) -> BufferSize {
    match buffer {
        DeviceBuffer::Frames(frames) if frames > 0 => BufferSize::Fixed(frames),
        _ => BufferSize::Default,
    }
}

/// Opens the default sound device with a buffer of `size`.
fn open_device(size: BufferSize) -> (OutputStatus, Result<Mixing, String>) {
    match open_sink(size) {
        Ok(mut device) => {
            device.log_on_drop(false);
            (OutputStatus::Device, Ok(Mixing::Device(device)))
        }
        Err(err) => (OutputStatus::None, Err(format!("no sound device: {err}"))),
    }
}

/// Opens the default device with a buffer of `size`. When the device does not take the size,
/// the log says so and the device gets the size that the system chooses. When that fails too,
/// or there is no default device, the library tries its own size and the other devices.
fn open_sink(size: BufferSize) -> Result<MixerDeviceSink, DeviceSinkError> {
    let Ok(builder) = DeviceSinkBuilder::from_default_device() else {
        return DeviceSinkBuilder::open_default_sink();
    };
    let err = match builder.with_buffer_size(size).open_stream() {
        Ok(sink) => return Ok(sink),
        Err(err) => err,
    };
    if let BufferSize::Fixed(frames) = size {
        log::warn!(
            "The sound device does not take a buffer of {frames} frames ({err}); \
             it gets the size that the system chooses"
        );
        let system = DeviceSinkBuilder::from_default_device()
            .and_then(|builder| builder.with_buffer_size(BufferSize::Default).open_stream());
        if system.is_ok() {
            return system;
        }
    }
    DeviceSinkBuilder::open_default_sink()
}

/// A stereo mixer that the program reads.
fn offline(sample_rate: u32) -> (OutputStatus, Result<Mixing, String>) {
    let Some(rate) = NonZero::new(sample_rate) else {
        return (OutputStatus::None, Err("the sample rate is 0".into()));
    };
    let (mixer, source) = rodio::mixer::mixer(STEREO, rate);
    (
        OutputStatus::Offline,
        Ok(Mixing::Offline(mixer, Mutex::new(source), rate)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_that_cannot_open_is_said_once() {
        let off = AudioSettings {
            output: AudioOutputKind::Off,
            ..AudioSettings::default()
        };
        let mut output = AudioOutput::default();
        output.open(off);
        output.open(off);
        output.say_no_output("again");
        assert_eq!(output.status(), OutputStatus::None);
        assert!(output.said.no_output);
        assert!(!output.is_open());
    }

    #[test]
    fn an_offline_output_renders_silence_without_sounds() {
        let mut output = AudioOutput::default();
        output.open(AudioSettings {
            output: AudioOutputKind::Offline { sample_rate: 8000 },
            ..AudioSettings::default()
        });
        let frames = output.render(64).expect("an offline output");
        assert_eq!(frames.len(), 64);
        assert!(frames.iter().all(|frame| *frame == [0.0, 0.0]));
    }

    #[test]
    fn req_audio_008_the_device_buffer_of_the_settings_reaches_the_stream() {
        let frames = |frames| AudioSettings {
            device_buffer: DeviceBuffer::Frames(frames),
            ..AudioSettings::default()
        };
        assert_eq!(
            buffer_size(frames(256).device_buffer),
            BufferSize::Fixed(256)
        );
        assert_eq!(buffer_size(DeviceBuffer::System), BufferSize::Default);
        assert_eq!(buffer_size(frames(0).device_buffer), BufferSize::Default);
        assert_eq!(
            buffer_size(AudioSettings::default().device_buffer),
            BufferSize::Fixed(DEFAULT_DEVICE_BUFFER)
        );
    }
}
