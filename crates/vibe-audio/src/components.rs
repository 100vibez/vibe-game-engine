//! The components of sound: [`AudioSource`] on an entity that makes a sound, and
//! [`AudioListener`] on the entity that hears, usually the camera.

use serde::{Deserialize, Serialize};

/// The group of a sound. A game turns each group up or down on its own, with
/// [`AudioVolumes`](crate::AudioVolumes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioGroup {
    /// Footsteps, doors, levers, hums: what happens in the world. The default.
    #[default]
    Effects,
    /// Music.
    Music,
}

/// How a sound placed in the world gets quieter with distance (ADR-0027).
///
/// Both keep full loudness up to [`AudioSource::min_distance`], and both are silent from
/// [`AudioSource::max_distance`] on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rolloff {
    /// `min_distance / distance`: the loudness halves (6 dB less) each time the distance
    /// doubles. This is how sound behaves in the open, and the default of OpenAL and of
    /// the Web Audio API.
    #[default]
    Inverse,
    /// From full loudness at `min_distance` down to silence at `max_distance`, in a straight
    /// line.
    Linear,
}

/// What a game asked a source to do, taken by the engine in the next active frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Play,
    Stop,
    Pause,
    Resume,
}

/// A sound that an entity makes: a file, how loud, how fast, and whether it is placed in
/// the world.
///
/// The file holds samples (WAV or Ogg Vorbis), or describes a sound that the engine computes
/// while it plays (`.vsound`, ADR-0118). Both play the same way: the group, the volumes, the
/// place in the world, `volume`, `pitch`, `looped`, play, stop, pause and resume.
///
/// An inactive entity holds its voice at the same sample. Its latest request waits
/// for the next active audio update. Explicit pause survives suspension.
///
/// The sound starts on its first active update unless `autoplay` is off. A game can start
/// it later with [`play`](Self::play). A sound placed in the world (`spatial`, the default) is
/// heard from the place of the entity, by the entity with the [`AudioListener`].
///
/// ```
/// use vibe_audio::{AudioGroup, AudioSource};
///
/// // The hum of a machine, from the place of its entity.
/// let hum = AudioSource::new("sounds/hum.ogg").looping();
/// // The music of the menu: not placed, read from the file while it plays.
/// let music = AudioSource::new("music/menu.ogg")
///     .in_group(AudioGroup::Music)
///     .looping()
///     .streaming()
///     .not_spatial();
/// // A jump that the engine computes, a little different at each play.
/// let jump = AudioSource::new("sounds/jump.vsound").without_autoplay();
/// assert!(hum.spatial && !music.spatial);
/// assert!(jump.is_computed() && !hum.is_computed());
/// ```
///
/// In a scene file it is written with the names of the fields; a field that is left out
/// takes its default:
///
/// ```json
/// "AudioSource": { "sound": "sounds/hum.ogg", "looped": true, "min_distance": 2.0 }
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSource {
    /// The file, by its path against the asset root: a WAV or Ogg Vorbis file, whose format
    /// is told by the content, or a `.vsound` file, told by its ending, which describes a
    /// sound that the engine computes for each play ([`SoundDescription`](crate::SoundDescription)).
    pub sound: String,
    /// The group whose volume applies. Default: `Effects`.
    pub group: AudioGroup,
    /// The factor on the amplitude: 1 plays the file as it is, 0.5 is 6 dB quieter, 0 is
    /// silent. Default: 1.
    pub volume: f32,
    /// The factor on the speed, which changes the pitch with it: 2 plays an octave higher
    /// in half the time. Default: 1.
    pub pitch: f32,
    /// Whether the sound starts again at its end, until it is stopped. Default: no.
    pub looped: bool,
    /// Whether the sound starts on its first active update. Default: yes.
    pub autoplay: bool,
    /// Whether the file is decoded while it plays, instead of all at once before. For
    /// music and other long sounds. A `.vsound` file ignores it. Default: no.
    pub streamed: bool,
    /// Whether the sound is placed at the entity and heard from the listener: quieter with
    /// distance, and to the left or the right. A sound that is not placed plays as the
    /// file is, as music does. Default: yes.
    pub spatial: bool,
    /// How the sound gets quieter with distance. Default: `Inverse`.
    pub rolloff: Rolloff,
    /// The distance in metres up to which the sound keeps its full loudness. Values below
    /// 0.01 count as 0.01. Default: 1.
    pub min_distance: f32,
    /// The distance in metres from which the sound is not heard. Default: 500.
    pub max_distance: f32,
    /// The seed of every play of a `.vsound` file: each play is then the same. `None`, the
    /// default, draws a new seed for each play from the output, so that each play differs
    /// and a run of the same game gives the same sounds again. A file of samples ignores it.
    pub seed: Option<u64>,
    /// Which sounds keep their voices when more play than the output has
    /// ([`AudioSettings::max_voices`](crate::AudioSettings::max_voices)): a sound of a lower
    /// priority gives way first, and among equal priorities the quietest as heard. Negative
    /// values give way before the default. A sound of the group `Music` never gives way.
    /// Default: 0.
    pub priority: i32,
    /// Whether the engine despawns the entity, and every entity under it, when a play has
    /// ended, in any way: after a full active update, so that the game reads it with
    /// [`AudioOutput::ended`](crate::AudioOutput::ended) first. Each play takes the value
    /// that the source has when it starts; a later change is for the next play. A pause
    /// does not end a play. Default: no, the entity stays (REQ-AUDIO-013).
    pub despawned_when_ended: bool,
    #[serde(skip)]
    request: Option<Request>,
}
vibe_core::component!(AudioSource);

impl Default for AudioSource {
    fn default() -> Self {
        Self {
            sound: String::new(),
            group: AudioGroup::Effects,
            volume: 1.0,
            pitch: 1.0,
            looped: false,
            autoplay: true,
            streamed: false,
            spatial: true,
            rolloff: Rolloff::Inverse,
            min_distance: 1.0,
            max_distance: 500.0,
            seed: None,
            priority: 0,
            despawned_when_ended: false,
            request: None,
        }
    }
}

impl AudioSource {
    /// A source of the file `sound`, with the defaults of every other field.
    #[must_use]
    pub fn new(sound: impl Into<String>) -> Self {
        Self {
            sound: sound.into(),
            ..Self::default()
        }
    }

    /// The same source in another group.
    #[must_use]
    pub fn in_group(mut self, group: AudioGroup) -> Self {
        self.group = group;
        self
    }

    /// The same source with another volume.
    #[must_use]
    pub fn with_volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    /// The same source with another pitch.
    #[must_use]
    pub fn with_pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }

    /// The same source, played in a loop.
    #[must_use]
    pub fn looping(mut self) -> Self {
        self.looped = true;
        self
    }

    /// The same source, decoded while it plays.
    #[must_use]
    pub fn streaming(mut self) -> Self {
        self.streamed = true;
        self
    }

    /// The same source, not placed in the world.
    #[must_use]
    pub fn not_spatial(mut self) -> Self {
        self.spatial = false;
        self
    }

    /// The same source, which waits for [`play`](Self::play).
    #[must_use]
    pub fn without_autoplay(mut self) -> Self {
        self.autoplay = false;
        self
    }

    /// The same source with other distances of full loudness and of silence.
    #[must_use]
    pub fn with_distances(mut self, min_distance: f32, max_distance: f32) -> Self {
        self.min_distance = min_distance;
        self.max_distance = max_distance;
        self
    }

    /// The same source with another rolloff.
    #[must_use]
    pub fn with_rolloff(mut self, rolloff: Rolloff) -> Self {
        self.rolloff = rolloff;
        self
    }

    /// The same source, whose `.vsound` file plays the same at each play, with `seed`.
    #[must_use]
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// The same source with another priority: a higher one keeps its voice when the output
    /// has no free voice.
    #[must_use]
    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    /// The same source, whose entity the engine despawns when a play has ended.
    #[must_use]
    pub fn despawning_when_ended(mut self) -> Self {
        self.despawned_when_ended = true;
        self
    }

    /// Whether the source names a `.vsound` file, a sound that the engine computes, by the
    /// ending of [`sound`](Self::sound); case is ignored. For a sound that is named by its
    /// identity, ask [`is_computed_file`] with the path that `AssetNames::path_of` gives.
    #[must_use]
    pub fn is_computed(&self) -> bool {
        is_computed_file(&self.sound)
    }

    /// Starts the sound from its beginning in the next active frame. A sound that plays already
    /// starts again, and how the last play ended is forgotten.
    pub fn play(&mut self) {
        self.request = Some(Request::Play);
    }

    /// Stops the sound in the next active frame: a sound that plays, is paused or waits to be loaded
    /// then ends as [`SoundEnd::Stopped`](crate::SoundEnd::Stopped).
    pub fn stop(&mut self) {
        self.request = Some(Request::Stop);
    }

    /// Pauses the sound in the next active frame.
    pub fn pause(&mut self) {
        self.request = Some(Request::Pause);
    }

    /// Goes on with a paused sound in the next active frame.
    pub fn resume(&mut self) {
        self.request = Some(Request::Resume);
    }

    /// Keep initial autoplay pending like any explicit request while inactive.
    pub(crate) fn queue_autoplay(&mut self) {
        if self.autoplay && self.request.is_none() {
            self.play();
        }
    }

    /// The latest request, taken once on an active update.
    pub(crate) fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }
}

/// The active entity that hears the sounds placed in the world: its position gives the distance
/// to each sound, and its rotation gives left and right. It belongs on the camera.
///
/// Without a listener, sounds placed in the world are silent. With more than one, the
/// engine uses one of them and says so once in the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioListener {}
vibe_core::component!(AudioListener);

/// The sounds of an entity wait: its [`AudioSource`], its rain and its wind do not start, as on
/// an entity that is off. What was asked for is done once the component is gone. The engine
/// puts it on the entities of a scene that nobody sees yet, and takes it away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundWaits;
vibe_core::component!(SoundWaits);

/// Whether a path is that of a `.vsound` file, a sound that the engine computes, by its ending;
/// case is ignored.
#[must_use]
pub fn is_computed_file(path: &str) -> bool {
    let ending = path.trim_end().rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|ending| ending.eq_ignore_ascii_case("vsound"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_that_is_left_out_takes_its_default() {
        let json = r#"{ "sound": "sounds/hum.wav", "looped": true, "min_distance": 2.0 }"#;
        let source: AudioSource = serde_json::from_str(json).expect("a source");
        let expected = AudioSource::new("sounds/hum.wav")
            .looping()
            .with_distances(2.0, 500.0);
        assert_eq!(source, expected);
    }

    #[test]
    fn a_request_is_taken_once() {
        let mut source = AudioSource::new("a.wav");
        source.play();
        assert_eq!(source.take_request(), Some(Request::Play));
        assert_eq!(source.take_request(), None);
    }

    // REQ-AUDIO-011, criterion 2
    #[test]
    fn req_audio_011_a_vsound_file_is_told_by_its_ending() {
        for name in ["sounds/jump.vsound", "JUMP.VSOUND", "a.b/jump.VSound"] {
            assert!(AudioSource::new(name).is_computed(), "{name}");
        }
        for name in ["sounds/jump.wav", "vsound", "sounds.vsound/jump.ogg", ""] {
            assert!(!AudioSource::new(name).is_computed(), "{name}");
        }
    }
}
