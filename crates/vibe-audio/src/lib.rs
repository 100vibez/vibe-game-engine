//! Sound for Vibe: sounds and music from WAV and Ogg Vorbis files, played once or in a loop,
//! with volume, pitch and groups, and sounds placed in the world (ADR-0027).
//!
//! A game puts an [`AudioSource`] on an entity that makes a sound, and an [`AudioListener`]
//! on the camera. [`AudioPlugin`], which `DefaultPlugins` of `vibe-engine` includes, plays
//! the sources: a sound placed in the world gets quieter with its distance to the listener
//! and comes from its side. [`AudioVolumes`] turns all sounds, the music or the effects up
//! and down.
//!
//! The files of the sounds are assets (ADR-0013): the engine reads and decodes them on its
//! loading threads into the stores `Assets<`[`Sound`]`>` and `Assets<`[`StreamedSound`]`>`,
//! and a source plays once its sound is there. This crate reads no file; the `AssetPlugin` of
//! `vibe-engine` loads the sounds.
//!
//! A [`SoundDescription`], the content of a `.vsound` file, describes a sound that the engine
//! computes instead of reading it from a file (ADR-0118). An [`AudioSource`] that names a
//! `.vsound` file plays it as it plays a file: the engine computes its samples on the thread
//! of the sound device, with a new seed for each play, which the output draws from a
//! generator that is seeded once. [`SoundDescription::render`] gives its samples without a
//! device, and the module [`synth`] has the parts it is made of.
//!
//! A [`SurfaceSounds`], the content of a `.vsurface` file, describes what a hit on a surface of
//! the world sounds like (ADR-0124): [`ImpactDescription::render`] gives the samples of a
//! [`Hit`] of a speed, a size and a seed. A [`Surface`] on an entity names its file. Nothing
//! plays a hit yet.
//!
//! The library under it, `rodio`, is private to this crate. Without a sound device the
//! engine runs, plays nothing and says so once in the log.
//!
//! ```
//! use vibe_audio::{AudioListener, AudioPlugin, AudioSettings, AudioOutputKind, AudioSource};
//! use vibe_core::{App, GlobalTransform, Transform};
//!
//! let mut app = App::new();
//! app.world_mut().insert_resource(AudioSettings {
//!     output: AudioOutputKind::Off,
//!     ..AudioSettings::default()
//! });
//! app.add_plugin(AudioPlugin);
//! let world = app.world_mut();
//! world.spawn((AudioListener::default(), Transform::default(), GlobalTransform::default()));
//! world.spawn((AudioSource::new("sounds/hum.ogg").looping(), Transform::default()));
//! app.update();
//! ```

mod components;
mod computed;
#[cfg(test)]
mod cost;
mod ended;
mod impacts;
mod limit;
mod made;
mod output;
mod plugin;
mod sound;
mod sounds;
mod spatial;
mod step_voices;
mod surface;
pub mod synth;
mod systems;
mod voice;
mod volumes;
mod weather;

pub use components::{
    is_computed_file, AudioGroup, AudioListener, AudioSource, Rolloff, SoundWaits,
};
pub use ended::SoundEnd;
pub use impacts::{impact_seed, ImpactSound, ImpactVoices, ImpactsByGame, IMPACT_PRIORITY};
pub use output::{
    AudioOutput, AudioOutputKind, AudioSettings, DeviceBuffer, OutputStatus, DEFAULT_DEVICE_BUFFER,
    DEFAULT_MAX_VOICES,
};
pub use plugin::AudioPlugin;
pub use sound::{RecordingOutput, Sound, SoundError, StreamedSound};
pub use spatial::{channel_gains, distance_gain, heard, pan_of, Heard, SMALLEST_MIN_DISTANCE};
pub use step_voices::{step_seed, StepDraw, StepSound, StepVoices, STEP_PRIORITY};
pub use surface::{Surface, SurfaceSounds};
pub use synth::description::{Envelope, SoundDescription, Variation, Vibrato, Wave};
pub use synth::impact::description::{Hit, ImpactBody, ImpactClick, ImpactDescription, ModeShape};
pub use systems::{AudioSystems, SMALLEST_PITCH};
pub use volumes::AudioVolumes;
pub use weather::{DripSound, FireSound, PourSound, RainSound, StreamSound, WindSound};

/// Version information for the audio crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiles the code samples of the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
