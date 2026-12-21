//! REQ-AUDIO-014, criteria 7 to 11: quiet hits, the limit on sounds, what repeats at other
//! frames, a pile of 50 boxes, and a ball of the 2D physics.

mod impact_common;

use std::time::Duration;

use glam::Vec3;
use impact_common::*;
use vibe_engine::audio::{
    impact_seed, AudioGroup, AudioOutput, AudioSource, Hit, ImpactDescription, ImpactSound,
    ImpactVoices,
};
use vibe_engine::prelude::*;
use vibe_engine::ImpactHit;

/// Criterion 8: of two hits released in one step, at 1 m and at 200 m from the listener,
/// only the near one starts; released in adjacent steps, both start, whether the steps run in
/// one frame or two.
#[test]
fn req_audio_014_a_hit_far_below_the_loudest_of_its_step_is_not_played() {
    for (apart, steps_in_a_frame, expected) in [(0, 1, 1), (1, 2, 2), (1, 1, 2)] {
        let mut app = world_with(Duration::from_millis(10), 32, Vec3::ZERO);
        let near = two_boxes(&mut app);
        without_gravity(&mut app);
        let far = (
            falling_box(&mut app, Some(WOOD), (0.4, 1.0), (5.0, 50.0)),
            falling_box(&mut app, Some(WOOD), (0.4, 1.0), (7.0, 50.0)),
        );
        load(&mut app);
        contact(&mut app, near, Vec3::new(-1.0, 0.0, 0.0), 1.0);
        if apart == 1 {
            run(&mut app, 1);
        }
        contact(&mut app, far, Vec3::new(-200.0, 0.0, 0.0), 1.0);
        run_frames(&mut app, 8, steps_in_a_frame);
        let hits = hits(&app);
        assert_eq!(hits.len(), expected, "{apart} {steps_in_a_frame}: {hits:?}");
        assert_eq!(voices(&app), 2 * expected, "the far hit starts no voice");
    }
}

/// Criterion 8: the cutoff compares the hits as the listener hears them at their release.
/// Two hits come at 1 m and at 200 m; before their window closes, the listener moves to the
/// far one, so it is the near one that is now 40 dB down and dropped.
#[test]
fn req_audio_014_the_cutoff_hears_the_hits_from_where_the_listener_is_at_the_release() {
    let mut app = world_with(Duration::from_millis(10), 32, Vec3::ZERO);
    let near = two_boxes(&mut app);
    let far = (
        falling_box(&mut app, Some(WOOD), (0.4, 1.0), (5.0, 50.0)),
        falling_box(&mut app, Some(WOOD), (0.4, 1.0), (7.0, 50.0)),
    );
    load(&mut app);
    contact(&mut app, near, Vec3::new(-1.0, 0.0, 0.0), 1.0);
    contact(&mut app, far, Vec3::new(-200.0, 0.0, 0.0), 1.0);
    run(&mut app, 1);
    move_listener(&mut app, Vec3::new(-200.0, 0.0, 0.0));
    run(&mut app, 4);
    let hits = hits(&app);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].pair, (far.0.min(far.1), far.0.max(far.1)));
}

/// Criterion 10, as amended: of two pairs released in one step, the pair whose lower entity
/// comes first in the order of `Entity` is released first. An entity whose place in the
/// world was used again comes after an older one of a higher place.
#[test]
fn req_audio_014_pairs_follow_the_order_of_entities_with_a_place_used_again() {
    let mut app = world_with(Duration::from_millis(10), 32, Vec3::ZERO);
    without_gravity(&mut app);
    let gone = falling_box(&mut app, None, (0.4, 1.0), (-9.0, 50.0));
    let boxes: Vec<Entity> = [-3.0, -1.0, 1.0]
        .map(|x| falling_box(&mut app, Some(WOOD), (0.4, 1.0), (x, 50.0)))
        .to_vec();
    let again = used_again(&mut app, gone);
    make_box(&mut app, again, Some(WOOD), (0.4, 1.0), (3.0, 50.0));
    load(&mut app);
    let place = |entity| place_of(entity).parse::<u32>().expect("a number");
    assert!(place(again) < place(boxes[2]), "a lower place");
    assert!(again > boxes[2], "after the older entity of a higher place");
    contact(
        &mut app,
        (boxes[0], boxes[1]),
        Vec3::new(-1.0, 0.0, 0.0),
        1.0,
    );
    contact(&mut app, (again, boxes[2]), Vec3::new(1.0, 0.0, 0.0), 1.0);
    run(&mut app, 5);
    let pairs: Vec<(Entity, Entity)> = hits(&app).iter().map(|hit| hit.pair).collect();
    assert_eq!(pairs, [(boxes[0], boxes[1]), (boxes[2], again)]);
    assert_eq!(hits(&app)[1].voices[0].entity, boxes[2]);
}

/// Despawns `gone` and gives an entity in its place, with a new generation. The library of
/// the ECS lets a place be used again only after 128 entities were despawned, so 128 more
/// empty ones are despawned after it.
fn used_again(app: &mut App, gone: Entity) -> Entity {
    let world = app.world_mut();
    let others: Vec<Entity> = (0..128).map(|_| world.spawn_empty()).collect();
    world.despawn(gone);
    for other in others {
        world.despawn(other);
    }
    let mut new = (0..256).map(|_| world.spawn_empty());
    new.find(|entity| place_of(*entity) == place_of(gone))
        .expect("the place of the despawned entity is used again")
}

/// A world whose files have the hum, with a looped source of it in `group`.
fn with_hum(app: &mut App, files: &Files, group: AudioGroup) -> Entity {
    files.write(HUM, hum());
    let source = AudioSource::new(HUM)
        .looping()
        .not_spatial()
        .in_group(group);
    app.world_mut().spawn(source)
}

/// Criterion 9: the voices of hits have a priority below the default: with one voice, a
/// source keeps it; with one voice free, only the louder voice of a hit plays.
#[test]
fn req_audio_014_impacts_give_way_before_the_sounds_of_the_game_and_the_quietest_first() {
    for (max, expected) in [(1, 1), (2, 2)] {
        let files = Files::default();
        let mut app = world_with_files(&files, Duration::from_millis(10), max);
        let source = with_hum(&mut app, &files, AudioGroup::Effects);
        let pair = two_boxes(&mut app);
        assert!(output(&app).is_playing(source));
        contact(&mut app, pair, Vec3::new(-1.0, 0.0, 0.0), 1.0);
        run(&mut app, 5);
        let hits = hits(&app);
        assert_eq!(hits.len(), 1);
        assert_eq!(output(&app).voices(), expected, "{max} voices");
        assert!(
            output(&app).is_playing(source),
            "{max} voices: the source keeps its voice"
        );
        let playing: Vec<ImpactSound> = output(&app).impacts().copied().collect();
        let louder = hits[0]
            .voices
            .iter()
            .max_by(|a, b| a.level.total_cmp(&b.level));
        let louder = louder.map(|voice| voice.sound);
        assert_eq!(
            playing,
            louder.into_iter().take(expected - 1).collect::<Vec<_>>()
        );
    }
}

/// Criterion 9: with one voice, two equal hits released in adjacent steps: in one frame the
/// first keeps the voice, in two frames the second takes it. Two hits of other pairs or steps
/// always have other seeds, so their levels differ: the test gives the voices of two equal
/// hits, at the same distance on either side, to the output itself, as the engine releases
/// them.
#[test]
fn req_audio_014_equal_hits_in_one_frame_and_in_two() {
    let hit = Hit {
        speed: 2.0,
        size: 0.4,
        seed: 7,
    };
    let equal = |x: f32| ImpactSound::new(ImpactDescription::default(), hit, Vec3::X * x);
    for (frames, kept) in [(1, -1.0), (2, 1.0)] {
        let mut app = world_with(Duration::from_millis(10), 1, Vec3::ZERO);
        load(&mut app);
        app.world_mut()
            .resource_mut::<ImpactVoices>()
            .push(equal(-1.0));
        if frames == 2 {
            run(&mut app, 1);
        }
        app.world_mut()
            .resource_mut::<ImpactVoices>()
            .push(equal(1.0));
        run(&mut app, 1);
        let playing: Vec<f32> = output(&app).impacts().map(|sound| sound.point.x).collect();
        assert_eq!(playing, [kept], "{frames} frames");
    }
}

/// The output of the app.
fn output(app: &App) -> &AudioOutput {
    app.world().resource::<AudioOutput>()
}

/// Criterion 10: the hits, their steps, levels, points and seeds are the same at frames of
/// 1/30 s and 1/60 s; each starts in the frame that runs its last step; the seed is made from
/// the first step, the pair and the entity; and the same frames give the same samples.
#[test]
fn req_audio_014_the_hits_and_their_seeds_do_not_depend_on_the_frames() {
    let (by_one, _) = run_scene(1);
    let (by_two, _) = run_scene(2);
    assert!(by_one.len() >= 2);
    let hits_of = |heard: &[(u64, ImpactHit)]| heard.iter().map(|(_, hit)| hit.clone()).collect();
    let (one, two): (Vec<ImpactHit>, Vec<ImpactHit>) = (hits_of(&by_one), hits_of(&by_two));
    assert_eq!(one, two, "the same hits at both frame rates");
    for (frame, hit) in &by_two {
        assert_eq!(
            *frame,
            hit.step.div_ceil(2),
            "the frame that runs its last step"
        );
    }
    let keys: Vec<(u64, (Entity, Entity))> = one.iter().map(|hit| (hit.step, hit.pair)).collect();
    assert!(keys.is_sorted(), "by the step of release, then the pair");
    for hit in &one {
        assert_eq!(hit.voices[0].entity, hit.pair.0, "the lower entity first");
        for voice in &hit.voices {
            let seed = impact_seed(hit.first_step, hit.pair, voice.entity);
            assert_eq!(voice.sound.hit.seed, seed);
        }
    }
    let (again, first) = run_scene(1);
    let (_, second) = run_scene(1);
    assert_eq!(again, by_one);
    assert_eq!(first, second, "the same frames give the same samples");
}

/// Two boxes that fall on the floor, run for 2 s in frames of `steps` steps: the hits, each
/// with the frame since the start, and the first 0.5 s of the mix.
fn run_scene(steps: u32) -> (Vec<(u64, ImpactHit)>, Vec<[f32; 2]>) {
    let mut app = world();
    floor(&mut app, Some(STONE));
    falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    falling_box(&mut app, Some(WOOD), (0.3, 1.0), (1.0, 1.5));
    load(&mut app);
    let start = app.world().resource::<Frames>().0;
    run_frames(&mut app, 120 / steps, steps);
    let frames = render(&mut app, 0.5);
    let heard = &app.world().resource::<Heard>().0;
    let hits = heard
        .iter()
        .map(|(frame, hit)| (frame - start, hit.clone()));
    (hits.collect(), frames)
}

/// The voices of impacts, frame by frame: those that were refused or gave way are never
/// louder than one that keeps playing.
#[derive(Default)]
struct Watch {
    /// The level of each voice that was released, by its seed.
    levels: std::collections::HashMap<u64, f32>,
    /// The voices that played after the last frame.
    before: Vec<u64>,
    /// The frames in which a voice was refused or gave way.
    refused: usize,
}

impl Watch {
    fn frame(&mut self, app: &App) {
        let frame = app.world().resource::<Frames>().0;
        let heard = &app.world().resource::<Heard>().0;
        let released = heard.iter().filter(|(at, _)| *at == frame);
        let mut new = Vec::new();
        for voice in released.flat_map(|(_, hit)| &hit.voices) {
            self.levels.insert(voice.sound.hit.seed, voice.level);
            new.push(voice.sound.hit.seed);
        }
        let now: Vec<u64> = output(app).impacts().map(|sound| sound.hit.seed).collect();
        let lost = new
            .iter()
            .chain(&self.before)
            .filter(|seed| !now.contains(seed));
        let lost: Vec<f32> = lost.map(|seed| self.levels[seed]).collect();
        if !lost.is_empty() {
            self.refused += 1;
            let loudest_lost = lost.iter().fold(0.0_f32, |top, level| top.max(*level));
            let kept = now.iter().map(|seed| self.levels[seed]);
            let quietest_kept = kept.fold(f32::MAX, f32::min);
            assert!(
                quietest_kept >= loudest_lost,
                "{quietest_kept} < {loudest_lost}"
            );
        }
        self.before = now;
    }
}

/// Criterion 11: 50 wood boxes that fall into a pile on the stone floor, with 32 voices and
/// two looped sources, one of the group `Music`. The test checks the decisions of the limit
/// frame by frame. It mixes nothing between the frames, so no voice ends during the run.
#[test]
fn req_audio_014_a_pile_of_50_boxes_fills_the_output_and_stays_within_the_limit() {
    let files = Files::default();
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let mut app = world_with_files(&files, step, 32);
    let effect = with_hum(&mut app, &files, AudioGroup::Effects);
    let music = with_hum(&mut app, &files, AudioGroup::Music);
    floor(&mut app, Some(STONE));
    pile(&mut app);
    load(&mut app);
    let (mut most, mut watch) = (0, Watch::default());
    for _ in 0..240 {
        run(&mut app, 1);
        let output = output(&app);
        most = most.max(output.voices());
        assert!(output.voices() <= 32, "{} voices", output.voices());
        assert!(output.is_playing(effect) && output.is_playing(music));
        watch.frame(&app);
    }
    let hits = hits(&app);
    assert_eq!(most, 32, "the output was full");
    assert!(
        watch.refused > 0,
        "a voice of an impact was refused or gave way"
    );
    let dt = step.as_secs_f64();
    for (index, hit) in hits.iter().enumerate() {
        let later = hits[index + 1..]
            .iter()
            .find(|other| other.pair == hit.pair);
        if let Some(later) = later {
            let apart = (later.first_step - hit.first_step) as f64 * dt;
            assert!(apart >= 0.03, "{:?} heard twice within 30 ms", hit.pair);
        }
    }
}
