//! REQ-AUDIO-013: a game reads how the play of a source ended, and a source can ask for its
//! entity to be despawned when it has.
//!
//! The offline mixer is read apart from the frames of the app, so a test decides when a
//! sound runs out of samples, and in which frame the engine sees it. No test needs a device
//! or waits.

mod common;

use common::*;
use vibe_audio::{AudioOutputKind, AudioSettings, AudioSource, SoundEnd};
use vibe_core::ecs::{Entity, Res, ResMut, SystemOrder, World};
use vibe_core::{App, Parent, Phase};

const SHORT: &str = "sounds/short.wav";
const QUIET: &str = "sounds/quiet.wav";
const TONE: &str = "sounds/tone.ogg";
const BEEP: &str = "sounds/beep.vsound";
const EMPTY: &str = "sounds/empty.wav";
const CUT: &str = "sounds/cut.wav";
const NOT_A_SOUND: &str = "sounds/not-a-sound.wav";

/// A computed sound of 0.05 s.
const BEEP_TEXT: &str = "wave = 'square'\npitch = 440.0\n\
    [envelope]\nattack = 0.0\ndecay = 0.0\nsustain = 1.0\nhold = 0.0\nrelease = 0.05\n";

/// An app with the files of the tests: 0.1 s at 0.5 and at 0, a streamed tone of 0.25 s, a
/// computed sound, a file without samples, a file cut short and bytes that are no sound.
fn sounds() -> App {
    let mut cut = level_wav(0.5, 0.1);
    cut.truncate(cut.len() / 2);
    app(&[
        (SHORT, level_wav(0.5, 0.1)),
        (QUIET, level_wav(0.0, 0.1)),
        (TONE, TONE_OGG.to_vec()),
        (BEEP, BEEP_TEXT.as_bytes().to_vec()),
        (EMPTY, wav(RATE, &[])),
        (CUT, cut),
        (NOT_A_SOUND, b"no sound here".to_vec()),
    ])
}

/// How the play of an entity ended.
fn ended(app: &App, entity: Entity) -> Option<SoundEnd> {
    output(app).ended(entity)
}

/// Changes the source of an entity.
fn change(app: &mut App, entity: Entity, edit: impl FnOnce(&mut AudioSource)) {
    let world = app.world_mut();
    edit(&mut world.get_mut::<AudioSource>(entity).expect("a source"));
}

/// Mixes `seconds` and runs a frame.
fn mix_and_update(app: &mut App, seconds: f32) {
    render(app, seconds);
    app.update();
}

/// An app whose output has `max` voices.
fn voices(max: usize) -> App {
    let mut app = sounds();
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        max_voices: max,
        ..AudioSettings::default()
    });
    app
}

/// Criterion 1: a sound that runs out of samples has finished, seen in the first frame after
/// its last sample, at any pitch, at no volume, and for a computed and a streamed sound.
#[test]
fn req_audio_013_a_sound_that_runs_out_has_finished() {
    let mut app = sounds();
    let fast = spawn(&mut app, AudioSource::new(SHORT).with_pitch(2.0));
    let slow = spawn(&mut app, AudioSource::new(SHORT));
    let muted = spawn(&mut app, AudioSource::new(SHORT).with_volume(0.0));
    let silent = spawn(&mut app, AudioSource::new(QUIET));
    let computed = spawn(&mut app, AudioSource::new(BEEP));
    let streamed = spawn(&mut app, AudioSource::new(TONE).streaming());
    app.update();
    mix_and_update(&mut app, 0.03);
    assert_eq!(ended(&app, fast), None);

    mix_and_update(&mut app, 0.04);
    assert_eq!(ended(&app, fast), Some(SoundEnd::Finished), "half the time");
    assert_eq!(ended(&app, computed), Some(SoundEnd::Finished));
    assert_eq!((ended(&app, slow), ended(&app, muted)), (None, None));

    mix_and_update(&mut app, 0.05);
    for source in [slow, muted, silent] {
        assert_eq!(ended(&app, source), Some(SoundEnd::Finished));
    }
    assert_eq!(ended(&app, streamed), None);
    // The streamed file has 0.25 s at 22,050 frames a second. Up to 1,024 more frames of
    // the file (46 ms) and a span of the mixer (11 ms) are allowed: 0.31 s in all.
    mix_and_update(&mut app, 0.19);
    assert_eq!(ended(&app, streamed), Some(SoundEnd::Finished));
    assert_eq!(output(&app).voices(), 0);
}

/// Criterion 2, and the notes: a file cut short ends as finished; one that no decoder
/// starts, one that is missing, a blank name and a name that nothing loads have failed.
#[test]
fn req_audio_013_a_sound_that_cannot_be_played_has_failed() {
    let mut app = sounds();
    let cut = spawn(&mut app, AudioSource::new(CUT));
    let failed = [
        spawn(&mut app, AudioSource::new(NOT_A_SOUND).streaming()),
        spawn(&mut app, AudioSource::new(NOT_A_SOUND)),
        spawn(&mut app, AudioSource::new("sounds/missing.wav")),
        spawn(&mut app, AudioSource::new("  ")),
    ];
    app.update();
    for source in failed {
        assert_eq!(ended(&app, source), Some(SoundEnd::Failed));
        assert!(!output(&app).is_waiting(source));
    }
    mix_and_update(&mut app, 0.1);
    assert_eq!(ended(&app, cut), Some(SoundEnd::Finished));
}

/// Criterion 2: without an output, a play ends at once as no output, also for a name that
/// cannot be played: the output is checked first.
#[test]
fn req_audio_013_without_an_output_a_play_ends_at_once() {
    let mut app = sounds();
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Off,
        ..AudioSettings::default()
    });
    let named = spawn(&mut app, AudioSource::new(SHORT));
    let blank = spawn(&mut app, AudioSource::new(""));
    app.update();
    assert_eq!(ended(&app, named), Some(SoundEnd::NoOutput));
    assert_eq!(ended(&app, blank), Some(SoundEnd::NoOutput));
}

/// Criterion 2: with one voice, a sound that gives way is displaced, and one that the limit
/// does not start is refused. A looped sound without samples ran out.
#[test]
fn req_audio_013_the_limit_on_voices_and_an_empty_loop_are_told_apart() {
    let mut app = voices(1);
    let low = spawn(&mut app, AudioSource::new(SHORT).with_priority(-1));
    app.update();
    let high = spawn(&mut app, AudioSource::new(SHORT).with_priority(1));
    app.update();
    let lower = spawn(&mut app, AudioSource::new(SHORT).with_priority(-2));
    app.update();
    assert_eq!(ended(&app, low), Some(SoundEnd::Displaced));
    assert_eq!(ended(&app, lower), Some(SoundEnd::Refused));
    assert_eq!(ended(&app, high), None);
    // The fade of the displaced sound gives no other end.
    mix_and_update(&mut app, 0.02);
    assert_eq!(ended(&app, low), Some(SoundEnd::Displaced));

    let mut app = sounds();
    let empty = spawn(&mut app, AudioSource::new(EMPTY).streaming().looping());
    app.update();
    mix_and_update(&mut app, 0.01);
    assert_eq!(ended(&app, empty), Some(SoundEnd::LoopRanOut));
}

/// Criteria 2 and 3: `stop` ends a sound that plays and one that waits as stopped; a stop
/// of a source that does not play does nothing.
#[test]
fn req_audio_013_a_stop_ends_a_play_and_a_wait() {
    let mut app = sounds();
    let playing = spawn(&mut app, AudioSource::new(SHORT));
    let idle = spawn(&mut app, AudioSource::new(SHORT).without_autoplay());
    app.update();
    // A world without asset stores: a named sound waits.
    let mut bare = App::new();
    bare.add_plugin(vibe_core::CorePlugin);
    bare.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        ..AudioSettings::default()
    });
    bare.add_plugin(vibe_audio::AudioPlugin);
    let waiting = spawn(&mut bare, AudioSource::new(SHORT));
    bare.update();
    assert!(output(&bare).is_waiting(waiting));

    change(&mut app, playing, AudioSource::stop);
    change(&mut app, idle, AudioSource::stop);
    change(&mut bare, waiting, AudioSource::stop);
    app.update();
    bare.update();
    assert_eq!(ended(&app, playing), Some(SoundEnd::Stopped));
    assert_eq!(ended(&bare, waiting), Some(SoundEnd::Stopped));
    assert!(!output(&bare).is_waiting(waiting));
    assert_eq!(ended(&app, idle), None);
}

/// Criterion 3: a silent tail, loop boundaries and a pause longer than the sound end
/// nothing; the paused sound resumes and finishes. A change of `looped` while it plays is
/// for the next play.
#[test]
fn req_audio_013_a_pause_and_a_loop_are_not_an_end() {
    let mut app = sounds();
    let paused = spawn(&mut app, AudioSource::new(SHORT));
    let looped = spawn(&mut app, AudioSource::new(SHORT).looping());
    let once = spawn(&mut app, AudioSource::new(SHORT));
    app.update();
    mix_and_update(&mut app, 0.02);
    change(&mut app, paused, AudioSource::pause);
    change(&mut app, looped, |source| source.looped = false);
    change(&mut app, once, |source| source.looped = true);
    app.update();
    for _ in 0..4 {
        mix_and_update(&mut app, 0.1);
    }
    assert_eq!((ended(&app, paused), ended(&app, looped)), (None, None));
    assert_eq!(ended(&app, once), Some(SoundEnd::Finished));

    change(&mut app, paused, AudioSource::resume);
    change(&mut app, looped, AudioSource::play);
    app.update();
    mix_and_update(&mut app, 0.12);
    assert_eq!(ended(&app, paused), Some(SoundEnd::Finished));
    assert_eq!(
        ended(&app, looped),
        Some(SoundEnd::Finished),
        "the new value"
    );
}

/// Criterion 4: reads, pause, resume and stop leave an end as it is. The setting to despawn
/// is taken when a play starts; a change while it loads is for the next play.
#[test]
fn req_audio_013_the_setting_is_taken_when_a_play_starts() {
    let mut app = sounds();
    let kept = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    let taken = spawn(&mut app, AudioSource::new(SHORT));
    app.update();
    change(&mut app, kept, |source| source.despawned_when_ended = false);
    change(&mut app, taken, |source| source.despawned_when_ended = true);
    app.update();
    mix_and_update(&mut app, 0.11);
    for request in [AudioSource::pause, AudioSource::resume, AudioSource::stop] {
        change(&mut app, taken, request);
        app.update();
        assert_eq!(ended(&app, taken), Some(SoundEnd::Finished));
    }
    assert!(!app.world().contains(kept), "the play asked to despawn");
    assert!(
        app.world().contains(taken),
        "the change was after the start"
    );
}

/// What two systems of the game read in the phase `Update` of each frame: the ends of the
/// entity of the test, and whether it was there.
#[derive(Default)]
struct Seen(Vec<(Option<SoundEnd>, Option<SoundEnd>)>);
vibe_core::resource!(Seen);

/// The entity whose end the systems of the game read.
struct Watched(Entity);
vibe_core::resource!(Watched);

fn first_reader(
    output: Res<vibe_audio::AudioOutput>,
    watched: Res<Watched>,
    mut seen: ResMut<Seen>,
) {
    seen.0.push((output.ended(watched.0), None));
}

fn second_reader(
    output: Res<vibe_audio::AudioOutput>,
    watched: Res<Watched>,
    mut seen: ResMut<Seen>,
) {
    if let Some(last) = seen.0.last_mut() {
        last.1 = output.ended(watched.0);
    }
}

/// An app whose game reads the end of `source` in each frame, with a child under it.
fn watched(source: AudioSource) -> (App, Entity, Entity) {
    let mut app = sounds();
    let entity = spawn(&mut app, source);
    let child = app.world_mut().spawn(Parent(entity));
    app.world_mut().insert_resource(Watched(entity));
    app.world_mut().insert_resource(Seen::default());
    app.add_system_in(Phase::Update, first_reader);
    app.add_system_in(Phase::Update, second_reader.after(first_reader));
    (app, entity, child)
}

/// Criterion 5: an end seen in a frame is read by every system of the game in the next
/// frame. With the setting, the entity and its child are gone at the end of that frame;
/// without it, they stay.
#[test]
fn req_audio_013_the_game_reads_the_end_for_one_frame_before_the_entity_goes() {
    for despawn in [false, true] {
        let mut source = AudioSource::new(SHORT);
        source.despawned_when_ended = despawn;
        let (mut app, entity, child) = watched(source);
        app.update();
        mix_and_update(&mut app, 0.11);
        assert_eq!(ended(&app, entity), Some(SoundEnd::Finished));
        assert!(app.world().contains(entity) && app.world().contains(child));

        app.update();
        let seen = &app.world().resource::<Seen>().0;
        let end = Some(SoundEnd::Finished);
        assert_eq!(seen.last(), Some(&(end, end)), "despawn {despawn}");
        let world: &World = app.world();
        assert_eq!(world.contains(entity), !despawn);
        assert_eq!(world.contains(child), !despawn);
        app.update();
        assert_eq!(app.world().contains(entity), !despawn);
    }
}

/// Criterion 5: every way a play ends gets the same frame before the entity goes.
#[test]
fn req_audio_013_every_end_gets_the_frame_before_the_entity_goes() {
    let mut app = voices(1);
    let kept = spawn(&mut app, AudioSource::new(SHORT).with_priority(1));
    app.update();
    let gone = |source: AudioSource| source.despawning_when_ended();
    let refused = spawn(&mut app, gone(AudioSource::new(SHORT)));
    let failed = spawn(&mut app, gone(AudioSource::new("sounds/missing.wav")));
    let stopped = spawn(&mut app, gone(AudioSource::new(SHORT).without_autoplay()));
    app.update();
    change(&mut app, stopped, AudioSource::play);
    change(&mut app, kept, AudioSource::stop);
    app.update();
    change(&mut app, stopped, AudioSource::stop);
    app.update();
    assert!(!app.world().contains(refused) && !app.world().contains(failed));
    assert_eq!(ended(&app, stopped), Some(SoundEnd::Stopped));
    app.update();
    assert!(!app.world().contains(stopped));
    assert_eq!(ended(&app, kept), Some(SoundEnd::Stopped));
    assert!(app.world().contains(kept), "it did not ask");
}

/// Criterion 6: a new play before the entity goes starts from the beginning, forgets the
/// end, and keeps the entity; it ends on its own.
#[test]
fn req_audio_013_a_new_play_replaces_the_end_and_the_despawn() {
    let mut app = sounds();
    let source = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    app.update();
    mix_and_update(&mut app, 0.11);
    assert_eq!(ended(&app, source), Some(SoundEnd::Finished));
    change(&mut app, source, AudioSource::play);
    app.update();
    assert_eq!(ended(&app, source), None);
    assert!(app.world().contains(source) && output(&app).is_playing(source));
    let frames = render(&mut app, 0.05);
    assert!(near(mean_level(&frames, 0), 0.5, 1e-3));
    app.update();
    mix_and_update(&mut app, 0.06);
    assert_eq!(ended(&app, source), Some(SoundEnd::Finished));
    app.update();
    assert!(!app.world().contains(source));
}

/// Criterion 6: a stop that is done before the engine sees the end of the samples is a stop.
#[test]
fn req_audio_013_a_stop_before_the_end_is_seen_is_a_stop() {
    let mut app = sounds();
    let source = spawn(&mut app, AudioSource::new(SHORT));
    app.update();
    render(&mut app, 0.11);
    change(&mut app, source, AudioSource::stop);
    app.update();
    assert_eq!(ended(&app, source), Some(SoundEnd::Stopped));
}

/// Criterion 6: a source that is removed and added again is a new source: it follows its
/// own autoplay, and the old end and despawn are gone. A source given again without being
/// removed keeps the play, its end and its despawn.
#[test]
fn req_audio_013_a_replaced_source_is_new_and_an_edited_one_is_not() {
    let mut app = sounds();
    let replaced = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    let edited = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    app.update();
    mix_and_update(&mut app, 0.11);
    let world = app.world_mut();
    world.remove::<AudioSource>(replaced);
    world.insert(
        replaced,
        AudioSource::new(SHORT).without_autoplay().not_spatial(),
    );
    let mut louder = world.get::<AudioSource>(edited).expect("a source").clone();
    louder.volume = 0.8;
    world.insert(edited, louder);
    app.update();

    assert!(app.world().contains(replaced), "the new source did not ask");
    assert_eq!(ended(&app, replaced), None);
    assert!(!output(&app).is_playing(replaced));
    assert!(!app.world().contains(edited), "the edit kept the despawn");
}

/// Criterion 6: removing a source or despawning its entity while it plays or waits for its
/// frame leaves no end and plays nothing more.
#[test]
fn req_audio_013_a_removed_source_leaves_nothing_behind() {
    let mut app = sounds();
    let removed = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    let despawned = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    app.update();
    mix_and_update(&mut app, 0.11);
    let world = app.world_mut();
    world.remove::<AudioSource>(removed);
    world.despawn(despawned);
    app.update();
    app.update();
    assert!(
        app.world().contains(removed),
        "without a source it is not taken away"
    );
    assert_eq!((ended(&app, removed), ended(&app, despawned)), (None, None));
    assert_eq!(output(&app).voices(), 0);
}

/// Criterion 6: a source removed in the frame in which another starts holds no voice: with
/// one voice, the new sound starts, and the old one gets no end, also when it is weaker.
#[test]
fn req_audio_013_a_removed_source_frees_its_voice_in_the_same_frame() {
    let mut app = voices(1);
    let music = AudioSource::new(SHORT).in_group(vibe_audio::AudioGroup::Music);
    let music = spawn(&mut app, music.looping());
    app.update();
    app.world_mut().remove::<AudioSource>(music);
    let effect = spawn(&mut app, AudioSource::new(SHORT).with_priority(-1));
    app.update();
    assert!(output(&app).is_playing(effect));
    assert_eq!((ended(&app, music), ended(&app, effect)), (None, None));

    app.world_mut().remove::<AudioSource>(effect);
    let stronger = spawn(&mut app, AudioSource::new(SHORT).with_priority(1));
    app.update();
    assert!(output(&app).is_playing(stronger));
    assert_eq!(ended(&app, effect), None, "not displaced: it had no source");
}

/// Criterion 5: a child source goes with the ancestor whose play asked for it, in the same
/// frame, and its voice is free at once: with two voices, two new sounds start then.
#[test]
fn req_audio_013_a_child_source_goes_with_its_ancestor() {
    let mut app = voices(2);
    let parent = spawn(&mut app, AudioSource::new(SHORT).despawning_when_ended());
    let child = AudioSource::new(SHORT).looping().not_spatial();
    let child = app.world_mut().spawn((child, Parent(parent)));
    app.update();
    mix_and_update(&mut app, 0.11);
    assert_eq!(ended(&app, parent), Some(SoundEnd::Finished));
    assert!(output(&app).is_playing(child));

    let next = [0, 1].map(|_| spawn(&mut app, AudioSource::new(SHORT)));
    app.update();
    assert!(!app.world().contains(parent) && !app.world().contains(child));
    assert_eq!(ended(&app, child), None);
    for source in next {
        assert!(
            output(&app).is_playing(source),
            "the voice of the child is free"
        );
    }
}

/// Criterion 6: a change of volume while a sound plays reaches it without a new start, and
/// one after its end keeps the end.
#[test]
fn req_audio_013_an_edit_keeps_the_play_and_the_end() {
    let mut app = sounds();
    let source = spawn(&mut app, AudioSource::new(SHORT));
    app.update();
    render(&mut app, 0.05);
    let mut quieter = app
        .world()
        .get::<AudioSource>(source)
        .expect("a source")
        .clone();
    quieter.volume = 0.5;
    app.world_mut().insert(source, quieter);
    app.update();
    let rest = render(&mut app, 0.06);
    let heard = heard_frames(&rest);
    assert!(
        (2_400..=2_400 + 512).contains(&heard),
        "{heard}: no new start"
    );
    assert!(near(rest[2_000][0], 0.25, 0.01), "{:?}", rest[2_000]);
    app.update();
    assert_eq!(ended(&app, source), Some(SoundEnd::Finished));
    change(&mut app, source, |source| source.volume = 1.0);
    app.update();
    assert_eq!(ended(&app, source), Some(SoundEnd::Finished));
}
