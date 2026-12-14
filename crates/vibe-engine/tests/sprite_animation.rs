//! Sprites that play the lists of frames of a sheet (REQ-RND-050).
//!
//! The tests run an app without a window. The files are in memory, and each frame is as long
//! as the test says.

mod asset_files;
mod sheet_files;

use std::time::Duration;

use asset_files::{settle, Seen};
use sheet_files::*;
use vibe_engine::ecs::{Changed, Entity, EventReader, EventWriter};
use vibe_engine::event;
use vibe_engine::prelude::*;

/// Notes the list of each end.
fn note_ends(mut ended: EventReader<SpriteAnimationEnded>, mut seen: ResMut<Seen>) {
    for event in ended.read() {
        seen.0.push(event.list.clone());
    }
}

fn ends(app: &App) -> &[String] {
    &app.world().resource::<Seen>().0
}

fn playing_noted(animation: SpriteAnimation) -> (App, Entity) {
    let (mut app, entity) = playing(animation);
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Collect, note_ends);
    (app, entity)
}

// Criterion 1
#[test]
fn req_rnd_050_a_sprite_shows_the_frames_of_its_list_at_their_times() {
    let mut app = still_app(&sheet_files());
    let look = Sprite {
        pixels_per_unit: 16.0,
        anchor: [0.5, 1.0],
        color: [1.0, 0.5, 0.25, 1.0],
        mirror_x: true,
        ..Sprite::new("sprites/other.png")
    };
    let walk = SpriteAnimation::new(HERO, "walk");
    let entity = app.world_mut().spawn((look.clone(), walk));

    // Until the sheet is loaded, the sprite is what the game made it.
    app.update();
    assert_eq!(sprite(&app, entity), &look);
    assert_eq!(animation(&app, entity).frame(), None);

    settle(&mut app);
    app.update();
    let expected = |index| Sprite {
        picture: Some(PICTURE.to_owned()),
        rect: Some(cell(index)),
        ..look.clone()
    };
    assert_eq!(sprite(&app, entity), &expected(4));
    for (length, index) in [(99, 4), (1, 5), (99, 5), (1, 6), (100, 7), (100, 4)] {
        millis(&mut app, length);
        assert_eq!(sprite(&app, entity), &expected(index), "after {length} ms");
        assert_eq!(animation(&app, entity).frame(), Some(index as usize - 4));
    }
}

#[test]
fn req_rnd_050_a_frame_has_its_own_time_or_a_rectangle_with_a_name() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "attack"));
    let sword = PictureRect::new(64, 0, 32, 16);
    for (length, rect) in [(49, cell(0)), (1, cell(1)), (199, cell(1)), (1, sword)] {
        millis(&mut app, length);
        assert_eq!(sprite(&app, entity).rect, Some(rect), "after {length} ms");
    }
}

// Criterion 2
#[test]
fn req_rnd_050_a_long_frame_goes_over_frames_and_repetitions() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk"));
    millis(&mut app, 250);
    assert_eq!(sprite(&app, entity).rect, Some(cell(6)));
    // Seven times the whole list, and 310 ms of the next time.
    millis(&mut app, 7 * 400 + 60);
    assert_eq!(sprite(&app, entity).rect, Some(cell(7)));

    change(&mut app, entity, |animation| animation.speed = 1e9);
    millis(&mut app, 100);
    change(&mut app, entity, |animation| animation.speed = f32::MAX);
    millis(&mut app, 10_000_000);
    let rect = sprite(&app, entity).rect.expect("a frame");
    assert!((4..8).any(|index| rect == cell(index)), "{rect:?}");
}

#[test]
fn req_rnd_050_the_time_does_not_drift() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk"));
    // 144 frames for each second. Each frame of the list ends between two of them.
    let length = Duration::from_nanos(6_944_444);
    let mut time = Duration::ZERO;
    for _ in 0..20_000 {
        pass(&mut app, length);
        time += length;
        let index = 4 + (time.as_nanos() / 100_000_000 % 4) as u32;
        assert_eq!(sprite(&app, entity).rect, Some(cell(index)), "{time:?}");
    }
}

// Criterion 3
#[test]
fn req_rnd_050_a_list_that_plays_once_stays_at_its_end_and_says_so_once() {
    let (mut app, entity) = playing_noted(SpriteAnimation::new(HERO, "walk").once());
    millis(&mut app, 399);
    assert!(!animation(&app, entity).has_ended());
    assert!(ends(&app).is_empty());
    for _ in 0..5 {
        millis(&mut app, 1);
        assert_eq!(sprite(&app, entity).rect, Some(cell(7)));
        assert!(animation(&app, entity).has_ended());
        assert_eq!(ends(&app), ["walk"]);
    }
    millis(&mut app, 10_000);
    assert_eq!(ends(&app), ["walk"]);
    // Nor does a game that writes the sprite after the end make it end again.
    let written = app.world_mut().get_mut::<Sprite>(entity);
    written.expect("a sprite").color = [1.0, 0.0, 0.0, 1.0];
    millis(&mut app, 10);
    assert_eq!(ends(&app), ["walk"]);

    // One frame that is longer than the list many times is one end.
    change(&mut app, entity, |animation| animation.play_once("attack"));
    app.update();
    assert_eq!(sprite(&app, entity).rect, Some(cell(0)));
    assert!(!animation(&app, entity).has_ended());
    millis(&mut app, 60_000);
    assert_eq!(ends(&app), ["walk", "attack"]);

    // The same list again ends again.
    change(&mut app, entity, |animation| animation.play_once("attack"));
    app.update();
    assert_eq!(sprite(&app, entity).rect, Some(cell(0)));
    millis(&mut app, 300);
    assert_eq!(ends(&app), ["walk", "attack", "attack"]);
}

#[test]
fn req_rnd_050_a_list_that_repeats_or_is_changed_before_its_end_says_nothing() {
    let (mut app, entity) = playing_noted(SpriteAnimation::new(HERO, "walk"));
    millis(&mut app, 5000);
    change(&mut app, entity, |animation| animation.play_once("attack"));
    app.update();
    millis(&mut app, 299);
    change(&mut app, entity, |animation| animation.play("walk"));
    millis(&mut app, 5000);
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));
    assert!(ends(&app).is_empty(), "{:?}", ends(&app));
}

// Criterion 4
#[test]
fn req_rnd_050_speed_and_pause() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk").with_speed(2.0));
    millis(&mut app, 49);
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));
    millis(&mut app, 1);
    assert_eq!(sprite(&app, entity).rect, Some(cell(5)));

    for speed in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        change(&mut app, entity, |animation| animation.speed = speed);
        millis(&mut app, 1000);
        assert_eq!(sprite(&app, entity).rect, Some(cell(5)), "{speed}");
    }
    change(&mut app, entity, |animation| {
        animation.speed = 1.0;
        animation.paused = true;
    });
    millis(&mut app, 1000);
    assert_eq!(sprite(&app, entity).rect, Some(cell(5)));
    change(&mut app, entity, |animation| animation.paused = false);
    millis(&mut app, 99);
    assert_eq!(sprite(&app, entity).rect, Some(cell(5)));
    millis(&mut app, 1);
    assert_eq!(sprite(&app, entity).rect, Some(cell(6)));
}

#[test]
fn req_rnd_050_play_goes_on_and_restart_starts_again() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk"));
    for index in [4, 5, 6] {
        change(&mut app, entity, |animation| animation.play("walk"));
        millis(&mut app, 99);
        assert_eq!(sprite(&app, entity).rect, Some(cell(index)));
        millis(&mut app, 1);
    }
    change(&mut app, entity, SpriteAnimation::restart);
    app.update();
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));
    millis(&mut app, 99);
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));

    // A list that has ended starts again when it is to repeat.
    change(&mut app, entity, |animation| animation.play_once("walk"));
    app.update();
    millis(&mut app, 1000);
    assert_eq!(sprite(&app, entity).rect, Some(cell(7)));
    change(&mut app, entity, |animation| animation.play("walk"));
    millis(&mut app, 100);
    assert_eq!(sprite(&app, entity).rect, Some(cell(5)));
    assert!(!animation(&app, entity).has_ended());
}

/// Asks for another list in the phase `Update`.
struct Press(&'static str);
event!(Press);

fn choose(mut pressed: EventReader<Press>, mut sprites: Query<&mut SpriteAnimation>) {
    for press in pressed.read() {
        for mut animation in &mut sprites {
            animation.play(press.0);
        }
    }
}

fn note_rect(sprites: Query<&Sprite>, mut seen: ResMut<Seen>) {
    let sprite = sprites.single().expect("one sprite");
    seen.0.push(format!("{:?}", sprite.rect));
}

// Criterion 5
#[test]
fn req_rnd_050_a_list_that_a_system_chooses_is_seen_in_the_same_frame() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk"));
    app.insert_resource(Seen::default());
    app.add_event::<Press>();
    app.add_system(choose);
    app.add_system_in(Phase::Collect, note_rect);
    millis(&mut app, 150);
    app.world_mut().send_event(Press("attack"));
    millis(&mut app, 30);
    let seen = [Some(cell(5)), Some(cell(0))].map(|rect| format!("{rect:?}"));
    assert_eq!(ends(&app), seen);
    // The new list began in that frame, so its first frame has its whole time.
    millis(&mut app, 49);
    assert_eq!(sprite(&app, entity).rect, Some(cell(0)));
}

#[test]
fn req_rnd_050_a_sheet_that_is_loaded_takes_the_place_of_another_in_the_same_frame() {
    let files = sheet_files();
    let coin = TEXT.replace(PICTURE, asset_files::WOOD);
    let coin = coin.split("[grid]").next().expect("the picture").to_owned();
    let coin = coin + "[rects]\nall = [0, 0, 4, 2]\n[lists.walk]\ntime = 1\nframes = [\"all\"]\n";
    files.write("sprites/coin.vsheet", coin.into_bytes());
    let mut app = still_app(&files);
    let walk = SpriteAnimation::new(HERO, "walk");
    let entity = app.world_mut().spawn((Sprite::default(), walk));
    let coin = SpriteAnimation::new("sprites/coin.vsheet", "walk");
    app.world_mut().spawn((Sprite::default(), coin));
    settle(&mut app);
    millis(&mut app, 100);

    change(&mut app, entity, |animation| {
        animation.sheet = "sprites/coin.vsheet".to_owned();
    });
    app.update();
    let shown = sprite(&app, entity);
    assert_eq!(shown.picture.as_deref(), Some(asset_files::WOOD));
    assert_eq!(shown.rect, Some(PictureRect::new(0, 0, 4, 2)));
    // The handle of the new picture is derived after the sprite is written.
    let picture = asset_files::handle(&app, asset_files::WOOD);
    let assets = app.world().get::<SpriteAssets>(entity);
    assert_eq!(assets.map(SpriteAssets::picture), Some(picture));
}

/// Notes the entities whose component was written.
fn note_changes(
    sprites: Query<Entity, Changed<Sprite>>,
    animations: Query<Entity, Changed<SpriteAnimation>>,
    mut changes: EventWriter<Changes>,
) {
    let counts = [sprites.iter().count(), animations.iter().count()];
    changes.send(Changes(counts));
}

struct Changes([usize; 2]);
event!(Changes);

fn sum_changes(mut changes: EventReader<Changes>, mut seen: ResMut<Seen>) {
    for Changes([sprites, animations]) in changes.read() {
        seen.0.push(format!("{sprites} {animations}"));
    }
}

// Criterion 6
#[test]
fn req_rnd_050_only_a_sprite_that_shows_another_part_is_written() {
    let (mut app, _) = playing(SpriteAnimation::new(HERO, "same"));
    app.insert_resource(Seen::default());
    app.add_event::<Changes>();
    app.add_system_in(Phase::Collect, (note_changes, sum_changes).chain());
    app.update();
    app.world_mut().resource_mut::<Seen>().0.clear();
    // Frames 2 and 3 of the list show the cell of frame 1. Frame 4 shows another, and then
    // the list starts again.
    for _ in 0..8 {
        millis(&mut app, 50);
    }
    let written = ["0 0", "0 0", "0 0", "0 0", "0 0", "1 0", "0 0", "1 0"];
    assert_eq!(ends(&app), written);
}

/// While a list plays, the part of the sprite is the engine's: what a game writes there is
/// replaced in the same frame. What it writes elsewhere stays.
#[test]
fn req_rnd_050_the_part_of_a_sprite_that_plays_is_that_of_its_frame() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk"));
    let mut written = app.world_mut().get_mut::<Sprite>(entity).expect("it");
    *written = Sprite::new("sprites/other.png").with_anchor([0.0, 0.0]);
    app.update();
    let shown = sprite(&app, entity);
    assert_eq!(shown.rect, Some(cell(4)));
    assert_eq!(shown.picture.as_deref(), Some(PICTURE));
    assert_eq!(shown.anchor, [0.0, 0.0]);
}

/// A sprite with no sheet, no list or a wrong name of either stays as it is.
#[test]
fn req_rnd_050_a_sprite_without_something_to_play_stays_as_it_is() {
    let mut app = still_app(&sheet_files());
    let look = Sprite::new("textures/wood.png");
    let wrong = [
        SpriteAnimation::new(HERO, "dance"),
        SpriteAnimation::new(HERO, ""),
        SpriteAnimation::new("", "walk"),
        SpriteAnimation::new("sprites/missing.vsheet", "walk"),
    ];
    let entities = wrong.map(|animation| app.world_mut().spawn((look.clone(), animation)));
    settle(&mut app);
    millis(&mut app, 1000);
    for entity in entities {
        assert_eq!(sprite(&app, entity), &look);
        assert_eq!(animation(&app, entity).frame(), None);
    }
    // A list that the sheet has plays from then on.
    change(&mut app, entities[0], |animation| animation.play("walk"));
    app.update();
    assert_eq!(sprite(&app, entities[0]).rect, Some(cell(4)));
}

/// How long a frame without a window takes with sprites that play, next to the same sprites
/// without. A measurement, not a check. Run it with `cargo test --release -p vibe-engine
/// --all-features --test sprite_animation -- --ignored --nocapture ten_thousand`.
#[test]
#[ignore = "a measurement"]
fn time_of_ten_thousand_playing_sprites() {
    // A frame of the list is 100 ms long, and one of the app 16 ms: with speeds around 1, a
    // sixth of the sprites shows another part in each frame.
    let mixed = |index: u32| 0.8 + (index % 41) as f32 * 0.01;
    let none = median_update(&|_| None);
    let play = |speed| SpriteAnimation::new(HERO, "walk").with_speed(speed);
    let paused = median_update(&|_| Some(play(0.0)));
    let playing = median_update(&|index| Some(play(mixed(index))));
    let every = median_update(&|_| Some(play(6.25)));
    println!("10000 sprites, {none:.3} ms for a frame in which nothing plays");
    for (what, time) in [
        ("that stand still", paused),
        ("of which a sixth changes", playing),
        ("that all change", every),
    ] {
        println!("{what}: {time:.3} ms, {:.3} ms more", time - none);
    }
}

/// The median time of a frame with 10,000 sprites, in milliseconds.
fn median_update(animation: &dyn Fn(u32) -> Option<SpriteAnimation>) -> f64 {
    let mut app = still_app(&sheet_files());
    for index in 0..10_000 {
        let sprite = Sprite::new(PICTURE).with_rect(cell(0));
        let parts = (Transform::default(), sprite);
        let entity = app.world_mut().spawn(parts);
        if let Some(animation) = animation(index) {
            app.world_mut().insert(entity, animation);
        }
    }
    settle(&mut app);
    let mut times = Vec::new();
    for frame in 0..600 {
        let start = std::time::Instant::now();
        millis(&mut app, 16);
        if frame >= 100 {
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}
