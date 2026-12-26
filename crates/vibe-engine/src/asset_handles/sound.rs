//! The handles of the sound that an `AudioSource` names (REQ-AUDIO-006, REQ-AUDIO-011).

use vibe_assets::{AssetNames, Handle};
use vibe_audio::{is_computed_file, AudioSource, Sound, SoundDescription, StreamedSound};

use super::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};

/// The handle of the sound that the `AudioSource` of an entity names (REQ-AUDIO-006).
///
/// A source that is not streamed names a [`Sound`], which is decoded whole on a loading
/// thread. A source that is streamed names a [`StreamedSound`], the bytes of its file, which
/// it decodes while it plays. One file that sources name both ways is two assets. A source
/// that names a `.vsound` file, by its ending, names a [`SoundDescription`], streamed or not.
/// A source without a file has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSourceAssets {
    sound: SoundHandle,
}
vibe_core::component!(AudioSourceAssets);

/// The handle of a sound, of one of its three kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SoundHandle {
    Decoded(Handle<Sound>),
    Streamed(Handle<StreamedSound>),
    Computed(Handle<SoundDescription>),
}

impl AudioSourceAssets {
    /// The sound, for a source that is not streamed.
    #[must_use]
    pub fn sound(&self) -> Option<Handle<Sound>> {
        match self.sound {
            SoundHandle::Decoded(sound) => Some(sound),
            _ => None,
        }
    }

    /// The file of the sound, for a source that is streamed.
    #[must_use]
    pub fn stream(&self) -> Option<Handle<StreamedSound>> {
        match self.sound {
            SoundHandle::Streamed(stream) => Some(stream),
            _ => None,
        }
    }

    /// The description, for a source that names a `.vsound` file.
    #[must_use]
    pub fn description(&self) -> Option<Handle<SoundDescription>> {
        match self.sound {
            SoundHandle::Computed(description) => Some(description),
            _ => None,
        }
    }
}

impl AssetHandles for AudioSourceAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(match self.sound {
            SoundHandle::Decoded(sound) => Named::Sound(sound.id()),
            SoundHandle::Streamed(stream) => Named::Stream(stream.id()),
            SoundHandle::Computed(description) => Named::Computed(description.id()),
        });
    }
}

impl NamesAssets for AudioSource {
    type Handles = AudioSourceAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<AudioSourceAssets> {
        if self.sound.trim().is_empty() {
            return None;
        }
        // An identity tells nothing of the kind of its file.
        let file = names.path_of(&self.sound);
        let sound = if is_computed_file(file.as_str()) {
            SoundHandle::Computed(names.handle(&self.sound))
        } else if self.streamed {
            SoundHandle::Streamed(names.handle(&self.sound))
        } else {
            SoundHandle::Decoded(names.handle(&self.sound))
        };
        Some(AudioSourceAssets { sound })
    }
}
