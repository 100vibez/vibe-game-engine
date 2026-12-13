//! The volumes of the groups of sounds, which a game sets for its players.

use crate::components::AudioGroup;

/// The volumes that a game sets for all sounds and for each [`AudioGroup`], as factors on
/// the amplitude: 1 is unchanged, 0 is silent.
///
/// The engine keeps it as a resource and applies a change in the same frame. The factor of a
/// sound is `master` times the factor of its group times its own volume.
///
/// ```
/// use vibe_audio::{AudioGroup, AudioVolumes};
///
/// let mut volumes = AudioVolumes::default();
/// volumes.music = 0.5;
/// volumes.master = 0.5;
/// assert_eq!(volumes.of(AudioGroup::Music), 0.25);
/// assert_eq!(volumes.of(AudioGroup::Effects), 0.5);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioVolumes {
    /// The factor on every sound.
    pub master: f32,
    /// The factor on the sounds of the group `Music`.
    pub music: f32,
    /// The factor on the sounds of the group `Effects`.
    pub effects: f32,
}
vibe_core::resource!(AudioVolumes);

impl Default for AudioVolumes {
    fn default() -> Self {
        Self {
            master: 1.0,
            music: 1.0,
            effects: 1.0,
        }
    }
}

impl AudioVolumes {
    /// The factor of a group, with the master factor. A negative or NaN factor counts as 0.
    #[must_use]
    pub fn of(&self, group: AudioGroup) -> f32 {
        let factor = match group {
            AudioGroup::Music => self.music,
            AudioGroup::Effects => self.effects,
        };
        non_negative(self.master) * non_negative(factor)
    }
}

/// The factor, or 0 for a negative or NaN one.
pub(crate) fn non_negative(factor: f32) -> f32 {
    if factor > 0.0 {
        factor
    } else {
        0.0
    }
}
