//! The systems of sound: they start what the game asks for, and give every playing sound
//! its gains from the world in each frame.

use glam::{Quat, Vec3};
use rodio::Source;
use vibe_assets::{AssetNames, Assets};
use vibe_core::ecs::{
    Changed, DetectChanges, DetectChangesMut, Entity, OptionalRes, Query, Res, ResMut, With,
};
use vibe_core::GlobalTransform;

use crate::components::{AudioListener, AudioSource, Request};
use crate::output::{AudioOutput, AudioSettings, Said};
use crate::sound::{Sound, StreamedSound};
use crate::sounds::{Found, SoundStores};
use crate::spatial::{channel_gains, heard, Heard};
use crate::volumes::{non_negative, AudioVolumes};

/// The smallest factor on the speed of a sound. A smaller pitch counts as this.
pub const SMALLEST_PITCH: f32 = 0.01;

/// The place and the rotation of the listener.
type Ear = (Vec3, Quat);

/// The systems of sound, in the phase `Derive`. The engine's systems of the assets run
/// before them, so that a sound that becomes loaded in a frame plays in that frame.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AudioSystems;
vibe_core::system_group!(AudioSystems);

/// Opens the output when the first source appears, and does what the game asked of each
/// source that changed. A request to play waits for the sound ([`start_waiting`]).
pub(crate) fn start_sources(
    mut output: ResMut<AudioOutput>,
    settings: OptionalRes<AudioSettings>,
    mut sources: Query<(Entity, &mut AudioSource), Changed<AudioSource>>,
) {
    let kind = settings
        .get()
        .map(|settings| settings.output)
        .unwrap_or_default();
    for (entity, mut source) in &mut sources {
        let mut request = source.bypass_change_detection().take_request();
        if source.is_added() {
            output.open(kind);
            if source.autoplay && request.is_none() {
                request = Some(Request::Play);
            }
        }
        if let Some(request) = request {
            act(&mut output, entity, request);
        }
    }
}

/// Does one request of a source. A source that waits for its sound keeps whether it was
/// paused, and starts so.
fn act(output: &mut AudioOutput, entity: Entity, request: Request) {
    match request {
        Request::Play => {
            output.stop(entity);
            if output.is_open() {
                output.waiting.insert(entity, false);
            }
        }
        Request::Stop => output.stop(entity),
        Request::Pause | Request::Resume => {
            let paused = request == Request::Pause;
            if let Some(waits_paused) = output.waiting.get_mut(&entity) {
                *waits_paused = paused;
            }
            let Some(voice) = output.voices.get(&entity) else {
                return;
            };
            if paused {
                voice.player.pause();
            } else {
                voice.player.play();
            }
        }
    }
}

/// The stores of the sounds, as a system reads them.
type Stores<'w> = (
    OptionalRes<'w, AssetNames>,
    OptionalRes<'w, Assets<Sound>>,
    OptionalRes<'w, Assets<StreamedSound>>,
);

/// A sound that waited and is loaded now: its entity, its samples and whether it was paused.
type Ready = (Entity, Box<dyn Source + Send>, bool);

/// Starts each sound that was asked to play and whose sound is loaded now, from its
/// beginning, paused if the game paused it while it waited. A sound that failed or cannot be
/// loaded, and one whose entity lost its source, no longer waits.
pub(crate) fn start_waiting(
    mut output: ResMut<AudioOutput>,
    (names, sounds, streams): Stores<'_>,
    volumes: Res<AudioVolumes>,
    listeners: Query<&GlobalTransform, With<AudioListener>>,
    sources: Query<(&AudioSource, Option<&GlobalTransform>)>,
) {
    if output.waiting.is_empty() {
        return;
    }
    let stores = SoundStores {
        names: names.get(),
        sounds: sounds.get(),
        streams: streams.get(),
    };
    let output = &mut *output;
    if !stores.exist() && !std::mem::replace(&mut output.said.no_stores, true) {
        log::warn!(
            "Sounds wait to be loaded, and the world has no asset stores: \
             the AssetPlugin of vibe-engine loads them"
        );
    }
    // A vector allocates only when a sound is ready, which is not in every frame.
    let mut ready: Vec<Ready> = Vec::new();
    let unplayable = &mut output.unplayable;
    output.waiting.retain(|entity, paused| {
        let Some((source, _)) = sources.get(*entity) else {
            return false;
        };
        match stores.find(source) {
            Found::Ready(samples) => ready.push((*entity, samples, *paused)),
            Found::Waiting => return true,
            Found::Failed => {}
            Found::Unplayable(reason) => {
                if unplayable.insert(source.sound.clone()) {
                    let name = &source.sound;
                    log::warn!("The sound \"{name}\" cannot be played: {reason}");
                }
            }
        }
        false
    });
    if ready.is_empty() {
        return;
    }
    let ear = ear_of(&listeners, &mut output.said);
    for (entity, samples, paused) in ready {
        let Some((source, transform)) = sources.get(entity) else {
            continue;
        };
        let gains = gains_of(source, transform, ear, &volumes);
        output.start(entity, source, (samples, paused), gains);
    }
}

/// Forgets the sounds that ended or whose entity lost its source, and gives every other one
/// its gains and its speed for this frame.
pub(crate) fn play_voices(
    mut output: ResMut<AudioOutput>,
    volumes: Res<AudioVolumes>,
    listeners: Query<&GlobalTransform, With<AudioListener>>,
    sources: Query<(&AudioSource, Option<&GlobalTransform>)>,
) {
    let output = &mut *output;
    let ear = ear_of(&listeners, &mut output.said);
    output.voices.retain(|entity, voice| {
        let keep = sources.get(*entity).is_some() && !voice.player.empty();
        if !keep {
            voice.player.stop();
        }
        keep
    });
    let mut unheard = false;
    for (entity, voice) in &mut output.voices {
        let Some((source, transform)) = sources.get(*entity) else {
            continue;
        };
        unheard |= source.spatial && ear.is_none();
        voice
            .controls
            .set(gains_of(source, transform, ear, &volumes));
        voice.controls.set_speed(speed_of(source.pitch));
    }
    if unheard && !std::mem::replace(&mut output.said.no_listener, true) {
        log::warn!("A sound placed in the world plays, and no entity has an AudioListener: it is not heard");
    }
}

/// The place and rotation of the listener, if there is one. With more than one, the first
/// that the query gives, and the log says so once.
fn ear_of(
    listeners: &Query<&GlobalTransform, With<AudioListener>>,
    said: &mut Said,
) -> Option<Ear> {
    let mut found = listeners.iter();
    let first = found.next()?;
    if found.next().is_some() && !std::mem::replace(&mut said.listeners, true) {
        log::warn!("More than one entity has an AudioListener: sounds are heard by one of them");
    }
    Some((first.position(), first.rotation()))
}

/// The gains of the left and the right channel of a source.
///
/// A source that is not spatial is heard as its file is. A spatial one is heard from its
/// place by the listener, and is silent without a listener; without a place of its own it is
/// heard as if at the listener.
pub(crate) fn gains_of(
    source: &AudioSource,
    transform: Option<&GlobalTransform>,
    ear: Option<Ear>,
    volumes: &AudioVolumes,
) -> (f32, f32) {
    let factor = volumes.of(source.group) * non_negative(source.volume);
    let heard = match (source.spatial, transform, ear) {
        (false, _, _) | (true, None, Some(_)) => Heard::MIDDLE,
        (true, _, None) => Heard::SILENT,
        (true, Some(place), Some((position, rotation))) => {
            heard(source, place.position(), position, rotation)
        }
    };
    let (left, right) = channel_gains(heard.pan);
    let gain = heard.gain * factor;
    (left * gain, right * gain)
}

/// The factor on the speed for a pitch: the pitch, and at least [`SMALLEST_PITCH`].
pub(crate) fn speed_of(pitch: f32) -> f32 {
    if pitch > SMALLEST_PITCH {
        pitch
    } else {
        SMALLEST_PITCH
    }
}
