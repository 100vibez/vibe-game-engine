//! The systems of sound: they start what the game asks for, and give every playing sound
//! its gains from the world in each frame.

use glam::{Quat, Vec3};
use vibe_assets::{AssetReader, AssetRoot};
use vibe_core::ecs::{
    Changed, DetectChanges, DetectChangesMut, Entity, OptionalRes, Query, Res, ResMut, With,
};
use vibe_core::GlobalTransform;

use crate::components::{AudioListener, AudioSource, Request};
use crate::output::{AudioOutput, AudioSettings, Said};
use crate::sounds::Files;
use crate::spatial::{channel_gains, heard, Heard};
use crate::volumes::{non_negative, AudioVolumes};

/// The smallest factor on the speed of a sound. A smaller pitch counts as this.
pub const SMALLEST_PITCH: f32 = 0.01;

/// The place and the rotation of the listener.
type Ear = (Vec3, Quat);

/// Opens the output when the first source appears, reads the files of new sources, and
/// does what the game asked of each source that changed.
pub(crate) fn start_sources(
    mut output: ResMut<AudioOutput>,
    settings: OptionalRes<AudioSettings>,
    reader: OptionalRes<AssetReader>,
    root: OptionalRes<AssetRoot>,
    volumes: Res<AudioVolumes>,
    listeners: Query<&GlobalTransform, With<AudioListener>>,
    mut sources: Query<(Entity, &mut AudioSource, Option<&GlobalTransform>), Changed<AudioSource>>,
) {
    let files = Files {
        reader: reader.get(),
        root: root.get(),
    };
    let kind = settings
        .get()
        .map(|settings| settings.output)
        .unwrap_or_default();
    let ear = ear_of(&listeners, &mut output.said);
    for (entity, mut source, transform) in &mut sources {
        let mut request = source.bypass_change_detection().take_request();
        if source.is_added() {
            output.open(kind);
            if output.is_open() {
                output.sounds.load(&source, files);
            }
            if source.autoplay && request.is_none() {
                request = Some(Request::Play);
            }
        }
        let Some(request) = request else {
            continue;
        };
        let gains = gains_of(&source, transform, ear, &volumes);
        act(&mut output, entity, &source, request, files, gains);
    }
}

/// Does one request of a source.
fn act(
    output: &mut AudioOutput,
    entity: Entity,
    source: &AudioSource,
    request: Request,
    files: Files,
    gains: (f32, f32),
) {
    match request {
        Request::Play => output.start(entity, source, files, gains),
        Request::Stop => output.stop(entity),
        Request::Pause => {
            if let Some(voice) = output.voices.get(&entity) {
                voice.player.pause();
            }
        }
        Request::Resume => {
            if let Some(voice) = output.voices.get(&entity) {
                voice.player.play();
            }
        }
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
