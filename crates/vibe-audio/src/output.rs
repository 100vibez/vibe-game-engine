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
use crate::ended::{Ends, SoundEnd};
use crate::impacts::ImpactPlaying;
use crate::limit::{admit, Held, Rank};
use crate::sounds::Play;
use crate::step_voices::StepPlaying;
use crate::synth::random::Random;
use crate::systems::speed_of;
use crate::voice::{Controls, STEREO};

/// The seed of the generator of the seeds of the plays: the same for every run, so that the
/// same input in the same order gives the same sounds.
pub(crate) const SEEDS: u64 = 0x5EED_5EED_5EED_5EED;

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

/// The most sounds that play at once by default. Measured on a desktop processor of 2018, in
/// release: 32 voices of the dearest sound, hits on metal at their start, take the device
/// thread about a quarter of the time of each buffer of 512 frames; 32 files about a
/// twentieth (REQ-AUDIO-012, `docs/systems/audio.md`).
pub const DEFAULT_MAX_VOICES: usize = 32;

/// The settings of the sound output. A game that wants another than the default inserts it
/// as a resource before the first sound appears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSettings {
    /// Where the sounds go.
    pub output: AudioOutputKind,
    /// The buffer of the sound device, for the output `Device`.
    pub device_buffer: DeviceBuffer,
    /// The most sounds that play at once, paused ones too. When a sound starts and all are
    /// taken, the weakest gives way and fades out within 5 ms: the lowest
    /// [`priority`](AudioSource::priority), then the quietest as heard, then the oldest. Music
    /// never gives way. A new sound that would be the weakest does not start. 0 plays
    /// nothing. Default: [`DEFAULT_MAX_VOICES`].
    pub max_voices: usize,
}
vibe_core::resource!(AudioSettings);

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            output: AudioOutputKind::default(),
            device_buffer: DeviceBuffer::default(),
            max_voices: DEFAULT_MAX_VOICES,
        }
    }
}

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
pub(crate) enum Mixing {
    /// The device reads the mixer. Closing the device stops it, so it is kept.
    Device(MixerDeviceSink),
    /// The program reads the mixer at a rate.
    Offline(Mixer, Mutex<MixerSource>, SampleRate),
}

impl Mixing {
    pub(crate) fn mixer(&self) -> &Mixer {
        match self {
            Self::Device(device) => device.mixer(),
            Self::Offline(mixer, ..) => mixer,
        }
    }

    /// The samples per second of the mix.
    pub(crate) fn rate(&self) -> SampleRate {
        match self {
            Self::Device(device) => device.config().sample_rate(),
            Self::Offline(.., rate) => *rate,
        }
    }
}

/// One playing sound of an entity.
pub(crate) struct Playing {
    pub player: Player,
    pub paused: bool,
    pub controls: Arc<Controls>,
    /// What decides whether it keeps its voice, as of the last frame.
    pub rank: Rank,
    /// When it started: a smaller number is older.
    pub started: u64,
    /// Whether it was looped when it started.
    pub looped: bool,
}

/// What names a sound that holds a voice.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Holder {
    /// The sound of the source of an entity.
    Source(Entity),
    /// A voice of a hit, by its number.
    Impact(u64),
    /// A voice of a step, by its number.
    Step(u64),
}

/// The sound output and the sounds that play. The engine keeps it as a resource.
///
/// A game reads from it whether the sound of an entity plays, and an offline output gives
/// its mixed samples.
pub struct AudioOutput {
    status: OutputStatus,
    pub(crate) mixing: Option<Mixing>,
    pub(crate) voices: HashMap<Entity, Playing>,
    /// The sounds that gave way and fade out. Each is kept until it ends, as dropping its
    /// player would cut it.
    pub(crate) fading: Vec<(Entity, Playing)>,
    /// The voices of hits on surfaces that play, which no entity has (REQ-AUDIO-014).
    pub(crate) impacts: Vec<ImpactPlaying>,
    /// The voices of steps of characters that play, which no entity has (REQ-AUDIO-026).
    pub(crate) steps: Vec<StepPlaying>,
    /// The voices of hits and steps that gave way and fade out, kept until they end.
    pub(crate) impacts_fading: Vec<Playing>,
    /// The most sounds that play at once, from the settings.
    max_voices: usize,
    /// The number of sounds started: the age of the next one.
    pub(crate) started: u64,
    /// The entities whose sound was asked to play and is not loaded yet, each with whether
    /// the game paused it while it waited.
    pub(crate) waiting: HashMap<Entity, bool>,
    /// The sounds that cannot be played and were said in the log, by name.
    pub(crate) unplayable: HashSet<String>,
    /// The things that were said once in the log.
    pub(crate) said: Said,
    /// How the plays ended, and which take their entity away.
    pub(crate) ends: Ends,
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
            fading: Vec::new(),
            impacts: Vec::new(),
            steps: Vec::new(),
            impacts_fading: Vec::new(),
            max_voices: DEFAULT_MAX_VOICES,
            started: 0,
            waiting: HashMap::new(),
            unplayable: HashSet::new(),
            said: Said::default(),
            ends: Ends::default(),
            seeds: Random::new(SEEDS),
        }
    }
}

impl AudioOutput {
    /// Connects one decoded recording to a dedicated open output.
    pub(crate) fn play_recording(&self, sound: Arc<crate::Sound>) -> Player {
        let mixing = self.mixing.as_ref().expect("recording output is open");
        let (player, queue) = Player::new();
        player.append(crate::voice::Samples::new(sound, false));
        mixing.mixer().add(queue);
        player
    }

    /// The state of the output.
    #[must_use]
    pub fn status(&self) -> OutputStatus {
        self.status
    }

    /// Whether an active entity has a playing sound. A paused or suspended voice
    /// is silent and still counts towards the voice limit.
    #[must_use]
    pub fn is_playing(&self, entity: Entity) -> bool {
        self.voices
            .get(&entity)
            .is_some_and(|voice| !voice.player.empty() && !voice.controls.held())
    }

    /// The number of sounds that play or are paused, at most
    /// [`AudioSettings::max_voices`]: those of sources, of hits on surfaces and of steps.
    /// The sounds that gave way and fade out are not counted.
    #[must_use]
    pub fn voices(&self) -> usize {
        self.voices.len() + self.impacts.len() + self.steps.len()
    }

    /// Whether the sound of an entity was asked to play and waits for its sound to be
    /// loaded. It starts, from its beginning, in the frame in which the sound is loaded.
    #[must_use]
    pub fn is_waiting(&self, entity: Entity) -> bool {
        self.waiting.contains_key(&entity)
    }

    /// How the last play of the sound of an entity ended, from the frame in which the engine
    /// sees the end until the sound is played again or its source is replaced. `None` while
    /// it plays, is paused or waits, and for a source that never played.
    ///
    /// A source that is [`despawned_when_ended`](AudioSource::despawned_when_ended) keeps its
    /// entity for one more frame, so that the systems of the game read the end in their next
    /// update (REQ-AUDIO-013). Suspension defers cleanup until after return (REQ-CORE-028).
    #[must_use]
    pub fn ended(&self, entity: Entity) -> Option<SoundEnd> {
        self.ends.of(entity)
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
        self.max_voices = settings.max_voices;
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

    /// Decides which of the sounds of `ranks` start, by the limit on voices, and fades out
    /// the sounds that give way to them. Gives for each whether it starts.
    pub(crate) fn make_room(&mut self, ranks: &[Rank]) -> Vec<bool> {
        let held_by = |holder: Holder, voice: &Playing| Held {
            entity: Some(holder),
            rank: voice.rank,
            started: voice.started,
        };
        let sources = (self.voices.iter())
            .filter(|(_, voice)| !voice.player.empty())
            .map(|(entity, voice)| held_by(Holder::Source(*entity), voice));
        let impacts = (self.impacts.iter())
            .filter(|impact| !impact.playing.player.empty())
            .map(|impact| held_by(Holder::Impact(impact.id), &impact.playing));
        let steps = (self.steps.iter())
            .filter(|step| !step.playing.player.empty())
            .map(|step| held_by(Holder::Step(step.id), &step.playing));
        let held = sources.chain(impacts).chain(steps).collect();
        let admission = admit(held, ranks, self.max_voices);
        for holder in admission.give_way {
            match holder {
                Holder::Source(entity) => self.give_way(entity),
                Holder::Impact(id) => self.impact_gives_way(id),
                Holder::Step(id) => self.step_gives_way(id),
            }
        }
        admission.start
    }

    /// Fades out the sound of an entity, which gives its voice to another. A paused sound is
    /// silent and stops at once.
    fn give_way(&mut self, entity: Entity) {
        let Some(voice) = self.voices.remove(&entity) else {
            return;
        };
        self.ends.end(entity, SoundEnd::Displaced);
        if voice.controls.held() {
            voice.player.stop();
            return;
        }
        voice.controls.fade_out();
        self.fading.push((entity, voice));
    }

    /// Starts what a source plays for an entity, or holds it paused. A sound of the entity
    /// that plays is stopped. A computed sound gets the seed of the source, or the next seed
    /// of the output. The limit on voices is not checked: [`make_room`](Self::make_room) is.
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
        let speed = speed_of(source.pitch);
        let rank = Rank::of(source, gains);
        let playing = self.new_voice(samples, (source.spatial, paused), (gains, speed), rank);
        if let Some(mut playing) = playing {
            playing.looped = source.looped;
            self.voices.insert(entity, playing);
        }
    }

    /// Stops the sound of an entity, or forgets that it waits to play.
    pub(crate) fn stop(&mut self, entity: Entity) {
        self.waiting.remove(&entity);
        if let Some(voice) = self.voices.remove(&entity) {
            voice.controls.hold(true);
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
