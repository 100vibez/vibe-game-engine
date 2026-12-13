//! The handles of the sound that an `AudioSource` names (REQ-AUDIO-006).

use vibe_assets::{AssetNames, Handle};
use vibe_audio::{AudioSource, Sound, StreamedSound};

use super::NamesAssets;
use crate::asset_loading::{AssetHandles, Named};

/// The handle of the sound that the `AudioSource` of an entity names (REQ-AUDIO-006).
///
/// A source that is not streamed names a [`Sound`], which is decoded whole on a loading
/// thread. A source that is streamed names a [`StreamedSound`], the bytes of its file, which
/// it decodes while it plays. One file that sources name both ways is two assets. A source
/// without a file has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSourceAssets {
    sound: SoundHandle,
}
vibe_core::component!(AudioSourceAssets);

/// The handle of a sound, of one of its two kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SoundHandle {
    Decoded(Handle<Sound>),
    Streamed(Handle<StreamedSound>),
}

impl AudioSourceAssets {
    /// The sound, for a source that is not streamed.
    #[must_use]
    pub fn sound(&self) -> Option<Handle<Sound>> {
        match self.sound {
            SoundHandle::Decoded(sound) => Some(sound),
            SoundHandle::Streamed(_) => None,
        }
    }

    /// The file of the sound, for a source that is streamed.
    #[must_use]
    pub fn stream(&self) -> Option<Handle<StreamedSound>> {
        match self.sound {
            SoundHandle::Decoded(_) => None,
            SoundHandle::Streamed(stream) => Some(stream),
        }
    }
}

impl AssetHandles for AudioSourceAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(match self.sound {
            SoundHandle::Decoded(sound) => Named::Sound(sound.id()),
            SoundHandle::Streamed(stream) => Named::Stream(stream.id()),
        });
    }
}

impl NamesAssets for AudioSource {
    type Handles = AudioSourceAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<AudioSourceAssets> {
        if self.sound.trim().is_empty() {
            return None;
        }
        let sound = if self.streamed {
            SoundHandle::Streamed(names.handle(&self.sound))
        } else {
            SoundHandle::Decoded(names.handle(&self.sound))
        };
        Some(AudioSourceAssets { sound })
    }
}
