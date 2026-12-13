//! The sound output of the engine: the device or an offline mixer, and the voices that play.

use std::collections::{HashMap, HashSet};
use std::num::NonZero;
use std::sync::{Arc, Mutex};

use rodio::mixer::{Mixer, MixerSource};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use vibe_core::ecs::Entity;

use crate::components::AudioSource;
use crate::systems::speed_of;
use crate::voice::{Controls, Voice, STEREO};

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

/// The settings of the sound output. A game that wants another than the default inserts it
/// as a resource before the first sound appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioSettings {
    /// Where the sounds go.
    pub output: AudioOutputKind,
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
    /// The program reads the mixer.
    Offline(Mixer, Mutex<MixerSource>),
}

impl Mixing {
    fn mixer(&self) -> &Mixer {
        match self {
            Self::Device(device) => device.mixer(),
            Self::Offline(mixer, _) => mixer,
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
        let Some(Mixing::Offline(_, source)) = &self.mixing else {
            return None;
        };
        let mut source = source.lock().ok()?;
        // The mixer gives nothing while it has no sound; that is silence.
        let mut next = || source.next().unwrap_or(0.0);
        Some((0..frames).map(|_| [next(), next()]).collect())
    }

    /// Opens the output of the settings, once. Says once in the log when there is none.
    pub(crate) fn open(&mut self, kind: AudioOutputKind) {
        if self.status != OutputStatus::NotOpen {
            return;
        }
        let (status, mixing) = match kind {
            AudioOutputKind::Device => open_device(),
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

    /// Starts `samples`, the sound of a source, for an entity, or holds it paused. A sound of
    /// the entity that plays is stopped.
    pub(crate) fn start(
        &mut self,
        entity: Entity,
        source: &AudioSource,
        (samples, paused): (Box<dyn Source + Send>, bool),
        gains: (f32, f32),
    ) {
        self.stop(entity);
        let Some(mixing) = &self.mixing else {
            return;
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

/// Opens the default sound device.
fn open_device() -> (OutputStatus, Result<Mixing, String>) {
    match DeviceSinkBuilder::open_default_sink() {
        Ok(mut device) => {
            device.log_on_drop(false);
            (OutputStatus::Device, Ok(Mixing::Device(device)))
        }
        Err(err) => (OutputStatus::None, Err(format!("no sound device: {err}"))),
    }
}

/// A stereo mixer that the program reads.
fn offline(sample_rate: u32) -> (OutputStatus, Result<Mixing, String>) {
    let Some(rate) = NonZero::new(sample_rate) else {
        return (OutputStatus::None, Err("the sample rate is 0".into()));
    };
    let (mixer, source) = rodio::mixer::mixer(STEREO, rate);
    (
        OutputStatus::Offline,
        Ok(Mixing::Offline(mixer, Mutex::new(source))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_that_cannot_open_is_said_once() {
        let mut output = AudioOutput::default();
        output.open(AudioOutputKind::Off);
        output.open(AudioOutputKind::Off);
        output.say_no_output("again");
        assert_eq!(output.status(), OutputStatus::None);
        assert!(output.said.no_output);
        assert!(!output.is_open());
    }

    #[test]
    fn an_offline_output_renders_silence_without_sounds() {
        let mut output = AudioOutput::default();
        output.open(AudioOutputKind::Offline { sample_rate: 8000 });
        let frames = output.render(64).expect("an offline output");
        assert_eq!(frames.len(), 64);
        assert!(frames.iter().all(|frame| *frame == [0.0, 0.0]));
    }
}
