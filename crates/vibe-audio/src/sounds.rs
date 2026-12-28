//! The sounds of the sources, found in the asset stores of the world (ADR-0013).
//!
//! The engine reads and decodes the file of a sound on its loading threads and puts it into
//! `Assets<Sound>`, or into `Assets<StreamedSound>` for a source that is streamed, or reads a
//! `.vsound` file into `Assets<SoundDescription>`. The systems of sound find it there by the
//! name in the source, and read no file.

use std::sync::Arc;

use rodio::Source;
use vibe_assets::{AssetNames, Assets, LoadState};

use crate::components::{is_computed_file, AudioSource};
use crate::sound::{stream, Sound, StreamedSound};
use crate::SoundDescription;

/// What a source plays once its sound is loaded.
pub(crate) enum Play {
    /// The samples of a file, from its beginning.
    File(Box<dyn Source + Send>),
    /// A decoded sound, or one that the game makes at the rate of the output.
    Sound(Arc<Sound>),
    /// A description, whose samples are computed with the seed of the play.
    Computed(SoundDescription),
}

/// What the stores hold for the sound of a source.
pub(crate) enum Found {
    /// What the source plays.
    Ready(Play),
    /// The sound is not loaded yet, and can still become loaded.
    Waiting,
    /// The sound failed: it is never played. The loading code has said why in the log.
    Failed,
    /// Nothing can ever load the sound of the source, for the reason given: it names no
    /// file, or no system of the assets knows its name.
    Unplayable(&'static str),
}

impl Found {
    /// What the state of a sound without data says.
    fn of(state: &LoadState) -> Self {
        if state.is_failed() {
            Self::Failed
        } else {
            Self::Waiting
        }
    }
}

/// The table of names and the three stores of sounds, as the systems of sound read them.
#[derive(Clone, Copy)]
pub(crate) struct SoundStores<'a> {
    pub names: Option<&'a AssetNames>,
    pub sounds: Option<&'a Assets<Sound>>,
    pub streams: Option<&'a Assets<StreamedSound>>,
    pub descriptions: Option<&'a Assets<SoundDescription>>,
}

impl SoundStores<'_> {
    /// Whether the world has the stores. Without them no sound is ever loaded.
    pub(crate) fn exist(&self) -> bool {
        self.names.is_some()
            && self.sounds.is_some()
            && self.streams.is_some()
            && self.descriptions.is_some()
    }

    /// The samples of the sound of a source, from its beginning, if it is loaded.
    pub(crate) fn find(&self, source: &AudioSource) -> Found {
        let name = source.sound.as_str();
        if name.trim().is_empty() {
            return Found::Unplayable("the source names no file");
        }
        let Some(names) = self.names else {
            return Found::Waiting;
        };
        if self.exist() && names.find::<Sound>(name).is_none() {
            // The systems of the assets run before those of sound and give every name of a
            // source a handle; a name without one is loaded by nothing.
            return Found::Unplayable("no system of the assets loads its file");
        }
        if is_computed_file(names.path_of(name).as_str()) {
            let (Some(descriptions), Some(handle)) = (self.descriptions, names.find(name)) else {
                return Found::Waiting;
            };
            return match descriptions.get(&handle) {
                Some(description) => Found::Ready(Play::Computed(*description)),
                None => Found::of(&descriptions.load_state(&handle)),
            };
        }
        if source.streamed {
            let (Some(streams), Some(handle)) = (self.streams, names.find(name)) else {
                return Found::Waiting;
            };
            let Some(sound) = streams.get(&handle) else {
                return Found::of(&streams.load_state(&handle));
            };
            return match stream(sound.bytes.clone(), source.looped) {
                Ok(samples) => Found::Ready(Play::File(samples)),
                Err(problem) => {
                    log::warn!("The sound \"{name}\" cannot be played: {problem}");
                    Found::Failed
                }
            };
        }
        let (Some(sounds), Some(handle)) = (self.sounds, names.find(name)) else {
            return Found::Waiting;
        };
        match sounds.share(handle.id()) {
            Some(sound) => Found::Ready(Play::Sound(sound)),
            None => Found::of(&sounds.load_state(&handle)),
        }
    }
}
