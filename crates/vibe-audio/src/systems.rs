//! The systems of sound: they start what the game asks for, and give every playing sound
//! its gains from the world in each frame.

use glam::{Quat, Vec3};
use vibe_assets::{AssetNames, Assets};
use vibe_core::ecs::{
    Active, Commands, DetectChanges, DetectChangesMut, Entity, Inactive, OptionalRes, Query, Res,
    ResMut, With,
};
use vibe_core::GlobalTransform;

use crate::components::{AudioListener, AudioSource, Request, SoundWaits};
use crate::ended::SoundEnd;
use crate::impacts::{heard_at_all, impact_rank, ImpactSound, ImpactVoices};
use crate::limit::Rank;
use crate::output::{AudioOutput, AudioSettings, Said};
use crate::sound::{Sound, StreamedSound};
use crate::sounds::{Found, Play, SoundStores};
use crate::spatial::{channel_gains, heard, Heard};
use crate::step_voices::{step_rank, StepSound, StepVoices};
use crate::volumes::{non_negative, AudioVolumes};
use crate::SoundDescription;

/// The smallest factor on the speed of a sound. A smaller pitch counts as this.
pub const SMALLEST_PITCH: f32 = 0.01;

/// The place and the rotation of the listener.
pub(crate) type Ear = (Vec3, Quat);

/// The systems of sound, in the phase `Derive`. The engine's systems of the assets run
/// before them, so that a sound that becomes loaded in a frame plays in that frame.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AudioSystems;
vibe_core::system_group!(AudioSystems);

/// Keep requests on inactive sources until the first active audio update.
/// A returning source need not have changed this frame. Handle requests before
/// releasing the hold, so a pending stop or replay cannot leak old samples.
pub(crate) fn start_sources(
    mut output: ResMut<AudioOutput>,
    settings: OptionalRes<AudioSettings>,
    mut sources: Query<(
        Entity,
        &mut AudioSource,
        Option<&Inactive>,
        Option<&SoundWaits>,
    )>,
) {
    let settings = settings.get().copied().unwrap_or_default();
    output.ends.next_frame();
    for (entity, mut source, inactive, waits) in &mut sources {
        if source.is_added() {
            output.open(settings);
            output.stop(entity);
            output.ends.forget(entity);
            source.bypass_change_detection().queue_autoplay();
        }
        if inactive.is_some() || waits.is_some() {
            if let Some(voice) = output.voices.get(&entity) {
                voice.controls.hold(true);
            }
            continue;
        }
        if let Some(request) = source.bypass_change_detection().take_request() {
            act(&mut output, entity, &source, request);
        }
    }
}

/// Despawns the entities whose play ended in an earlier frame and that asked for it, after
/// the requests of this frame: a new play keeps the entity. An entity that lost its source
/// since is not taken away.
pub(crate) fn despawn_ended(
    mut output: ResMut<AudioOutput>,
    sources: Query<Entity, (With<AudioSource>, Active)>,
    mut commands: Commands,
) {
    for entity in output.ends.take_due(|entity| sources.get(entity).is_some()) {
        commands.despawn(entity);
    }
}

/// Stops and forgets the sounds of the entities that lost their source, also those that
/// [`despawn_ended`] took away with an ancestor, before a new sound asks for a voice: a sound
/// without a source holds no voice and gets no end.
pub(crate) fn forget_sourceless(
    mut output: ResMut<AudioOutput>,
    sources: Query<Entity, With<AudioSource>>,
) {
    let has_source = |entity: Entity| sources.get(entity).is_some();
    let output = &mut *output;
    output.voices.retain(|entity, voice| {
        let keep = has_source(*entity);
        if !keep {
            voice.player.stop();
        }
        keep
    });
    output.waiting.retain(|entity, _| has_source(*entity));
    output.ends.retain(has_source);
}

/// Does one request of a source. A source that waits for its sound keeps whether it was
/// paused, and starts so. A play without an output ends at once.
fn act(output: &mut AudioOutput, entity: Entity, source: &AudioSource, request: Request) {
    match request {
        Request::Play => {
            output.stop(entity);
            output.ends.begin(entity, source.despawned_when_ended);
            if output.is_open() {
                output.waiting.insert(entity, false);
            } else {
                output.ends.end(entity, SoundEnd::NoOutput);
            }
        }
        Request::Stop => {
            if output.is_waiting(entity) || output.voices.contains_key(&entity) {
                output.stop(entity);
                output.ends.end(entity, SoundEnd::Stopped);
            }
        }
        Request::Pause | Request::Resume => {
            let paused = request == Request::Pause;
            if let Some(waits_paused) = output.waiting.get_mut(&entity) {
                *waits_paused = paused;
            }
            if let Some(voice) = output.voices.get_mut(&entity) {
                voice.paused = paused;
                if paused {
                    voice.controls.hold(true);
                }
            }
        }
    }
}

/// The stores of the sounds, as a system reads them.
type Stores<'w> = (
    OptionalRes<'w, AssetNames>,
    OptionalRes<'w, Assets<Sound>>,
    OptionalRes<'w, Assets<StreamedSound>>,
    OptionalRes<'w, Assets<SoundDescription>>,
);

/// The settings of the output, as a system reads them.
type Settings<'w> = OptionalRes<'w, AudioSettings>;

/// The volumes, the queues of hits and steps of the frame, and the settings.
type OneShotQueues<'w> = (
    Res<'w, AudioVolumes>,
    ResMut<'w, ImpactVoices>,
    ResMut<'w, StepVoices>,
    Settings<'w>,
);

/// A sound that waited and is loaded now: its entity, what it plays and whether it was
/// paused.
type Ready = (Entity, Play, bool);

/// Starts each sound that was asked to play and whose sound is loaded now, from its
/// beginning, paused if the game paused it while it waited, within the limit on voices. A
/// sound that failed or cannot be loaded, one whose entity lost its source, and one that the
/// limit does not start no longer waits.
///
/// The sounds that start in one frame start in the order of their entities, so that each
/// computed sound gets the same seed in every run of the same input. The voices of hits of
/// the frame ask for voices with them, after them ([`ImpactVoices`]).
pub(crate) fn start_waiting(
    mut output: ResMut<AudioOutput>,
    (names, sounds, streams, descriptions): Stores<'_>,
    (volumes, mut impacts, mut steps, settings): OneShotQueues<'_>,
    listeners: Query<&GlobalTransform, (With<AudioListener>, Active)>,
    sources: Query<(&AudioSource, Option<&GlobalTransform>)>,
    inactive: Query<Entity, With<Inactive>>,
) {
    let (hits, steps) = (impacts.take(), steps.take());
    let weather = output.weather.requests();
    let struck = !hits.is_empty() || !steps.is_empty() || !weather.is_empty();
    if output.waiting.is_empty() && !struck {
        return;
    }
    if struck {
        // The first hit, step or sound of the weather opens the output, as the first source
        // does.
        output.open(settings.get().copied().unwrap_or_default());
    }
    let stores = SoundStores {
        names: names.get(),
        sounds: sounds.get(),
        streams: streams.get(),
        descriptions: descriptions.get(),
    };
    let output = &mut *output;
    if !output.waiting.is_empty() {
        warn_if_missing(&stores, &mut output.said);
    }
    let mut ready = take_ready(output, &stores, (&sources, &inactive));
    if ready.is_empty() && !struck {
        return;
    }
    ready.sort_unstable_by_key(|(entity, ..)| *entity);
    let ear = ear_of(&listeners, &mut output.said);
    let heard = OneShots::heard(hits, steps, ear, &volumes);
    start_ready(output, (ready, heard), weather, |entity| {
        let (source, transform) = sources.get(entity)?;
        Some((source, gains_of(source, transform, ear, &volumes)))
    });
}

/// Takes from the waiting sounds those that are loaded now, and forgets those that failed,
/// cannot be loaded or lost their source; the others, and those of inactive entities, keep
/// waiting.
fn take_ready(
    output: &mut AudioOutput,
    stores: &SoundStores<'_>,
    (sources, inactive): (
        &Query<(&AudioSource, Option<&GlobalTransform>)>,
        &Query<Entity, With<Inactive>>,
    ),
) -> Vec<Ready> {
    // A vector allocates only when a sound is ready, which is not in every frame.
    let mut ready: Vec<Ready> = Vec::new();
    let (unplayable, ends) = (&mut output.unplayable, &mut output.ends);
    output.waiting.retain(|entity, paused| {
        let Some((source, _)) = sources.get(*entity) else {
            return false;
        };
        if inactive.get(*entity).is_some() {
            return true;
        }
        match stores.find(source) {
            Found::Ready(samples) => ready.push((*entity, samples, *paused)),
            Found::Waiting => return true,
            Found::Failed => ends.end(*entity, SoundEnd::Failed),
            Found::Unplayable(reason) => {
                ends.end(*entity, SoundEnd::Failed);
                if unplayable.insert(source.sound.clone()) {
                    let name = &source.sound;
                    log::warn!("The sound \"{name}\" cannot be played: {reason}");
                }
            }
        }
        false
    });
    ready
}

fn warn_if_missing(stores: &SoundStores<'_>, said: &mut Said) {
    if !stores.exist() && !std::mem::replace(&mut said.no_stores, true) {
        log::warn!(
            "Sounds wait to be loaded, and the world has no asset stores: \
             the AssetPlugin of vibe-engine loads them"
        );
    }
}

/// Starts the sounds that are ready, in their order, then the voices of hits with their
/// gains, within the limit on voices: the sounds that give way to them fade out, and those
/// that the limit refuses do not start. `heard` gives the source of an entity and its gains.
fn start_ready<'a>(
    output: &mut AudioOutput,
    (ready, heard_now): (Vec<Ready>, OneShots),
    weather: Vec<(crate::weather::Key, Rank)>,
    heard: impl Fn(Entity) -> Option<(&'a AudioSource, (f32, f32))>,
) {
    let mut starts = Vec::with_capacity(ready.len());
    for (entity, play, paused) in ready {
        if let Some((source, gains)) = heard(entity) {
            starts.push((entity, source, (play, paused), gains));
        }
    }
    let sources = starts
        .iter()
        .map(|(_, source, _, gains)| Rank::of(source, *gains));
    let struck = (heard_now.hits.iter()).map(|(hit, gains)| impact_rank(hit, *gains));
    let stepped = (heard_now.steps.iter()).map(|(step, gains)| step_rank(step, *gains));
    let ranks: Vec<Rank> = sources
        .chain(struck)
        .chain(weather.iter().map(|(_, rank)| *rank))
        .chain(stepped)
        .collect();
    let mut chosen = output.make_room(&ranks).into_iter();
    for ((entity, source, play, gains), chosen) in starts.into_iter().zip(chosen.by_ref()) {
        if chosen {
            output.start(entity, source, play, gains);
        } else {
            output.ends.end(entity, SoundEnd::Refused);
        }
    }
    for ((hit, gains), chosen) in heard_now.hits.into_iter().zip(chosen.by_ref()) {
        if chosen {
            output.start_impact(hit, gains);
        }
    }
    for ((key, rank), chosen) in weather.into_iter().zip(chosen.by_ref()) {
        if chosen {
            output.start_weather(key, rank);
        }
    }
    for ((step, gains), chosen) in heard_now.steps.into_iter().zip(chosen) {
        if chosen {
            output.start_step(step, gains);
        }
    }
}

/// The voices of hits and steps of a frame that would be heard, with their gains.
struct OneShots {
    hits: Vec<(ImpactSound, (f32, f32))>,
    steps: Vec<(StepSound, (f32, f32))>,
}

impl OneShots {
    /// Those of `hits` and `steps` that the listener at `ear` would hear at all.
    fn heard(
        hits: Vec<ImpactSound>,
        steps: Vec<StepSound>,
        ear: Option<Ear>,
        volumes: &AudioVolumes,
    ) -> Self {
        let hits = (hits.into_iter())
            .map(|hit| (hit, hit.gains(ear, volumes)))
            .filter(|(_, gains)| heard_at_all(*gains))
            .collect();
        let steps = (steps.into_iter())
            .map(|step| {
                let gains = step.gains(ear, volumes);
                (step, gains)
            })
            .filter(|(_, gains)| heard_at_all(*gains))
            .collect();
        Self { hits, steps }
    }
}

/// Notes how the sounds that ran out of samples ended. Forgets them, the sounds whose entity
/// lost its source and the sounds that gave way and have faded out. Gives every other one
/// its gains, its speed and its rank for this frame.
pub(crate) fn play_voices(
    mut output: ResMut<AudioOutput>,
    volumes: Res<AudioVolumes>,
    listeners: Query<&GlobalTransform, (With<AudioListener>, Active)>,
    sources: Query<(&AudioSource, Option<&GlobalTransform>)>,
    inactive: Query<Entity, With<Inactive>>,
    suspended_listeners: Query<
        Entity,
        (With<AudioListener>, With<Inactive>, With<GlobalTransform>),
    >,
) {
    let output = &mut *output;
    let ear = ear_of(&listeners, &mut output.said);
    let held_listener = ear.is_none() && suspended_listeners.iter().next().is_some();
    let ends = &mut output.ends;
    output.voices.retain(|entity, voice| {
        let has_source = sources.get(*entity).is_some();
        let keep = has_source && !voice.player.empty();
        if !keep {
            voice.player.stop();
        }
        if has_source && !keep {
            let end = if voice.looped {
                SoundEnd::LoopRanOut
            } else {
                SoundEnd::Finished
            };
            ends.end(*entity, end);
        }
        keep
    });
    update_fades(output, &inactive);
    output.play_impacts(ear, &volumes);
    output.play_steps(ear, &volumes);
    let mut unheard = false;
    for (entity, voice) in &mut output.voices {
        let Some((source, transform)) = sources.get(*entity) else {
            continue;
        };
        if inactive.get(*entity).is_some() {
            continue;
        }
        let missing = source.spatial && ear.is_none();
        unheard |= missing;
        voice.controls.set_unheard(missing && held_listener);
        let gains = gains_of(source, transform, ear, &volumes);
        voice.controls.set(gains);
        voice.controls.set_speed(speed_of(source.pitch));
        voice.rank = Rank::of(source, gains);
        voice.controls.hold(voice.paused);
    }
    if unheard && !std::mem::replace(&mut output.said.no_listener, true) {
        log::warn!("A sound placed in the world plays, and no entity has an AudioListener: it is not heard");
    }
}

/// A displaced play is over. If its branch goes inactive before the fade
/// finishes, cut the tail permanently.
fn update_fades(output: &mut AudioOutput, inactive: &Query<Entity, With<Inactive>>) {
    output.fading.retain(|(entity, voice)| {
        // A branch held before Input can be despawned before Derive.
        if voice.controls.held() || inactive.get(*entity).is_some() {
            voice.controls.hold(true);
            voice.player.stop();
            return false;
        }
        !voice.player.empty()
    });
}

/// The place and rotation of the listener, if there is one. With more than one, the first
/// that the query gives, and the log says so once.
fn ear_of(
    listeners: &Query<&GlobalTransform, (With<AudioListener>, Active)>,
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
