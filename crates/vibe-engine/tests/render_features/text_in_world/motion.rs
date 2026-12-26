//! Temporal anti-aliasing and text that moves (REQ-TEXT-006, criterion 7).

use super::stage::*;
use crate::common::*;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

/// How many frames a text moves.
const FRAMES: u32 = 20;
/// How many frames later the motion can start until the sample places of temporal smoothing
/// begin a new round.
const STARTS: u32 = 16;

/// A black wall behind the texts. It stands still, so nothing but the text itself can tell how
/// the text moves.
fn wall() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, DISTANCE), Vec3::ZERO);
    let (place, size) = (Vec3::new(0.0, 0.0, -1.0), Vec3::new(30.0, 30.0, 0.5));
    scene.cube(place, size, matte(0.0, 0.0, 0.0));
    scene
}

fn stage() -> Option<Stage> {
    Stage::of(wall(), &smoothing(Smoothing::Temporal))
}

/// The light of a text in motion, as parts of the light that it has when everything stands
/// still at the end.
struct Trail {
    /// The light where the text is not.
    behind: f32,
    /// The light that the text lacks where it is.
    lost: f32,
    /// How much more light it has in all. Too much in one place hides what is lost in another.
    more: f32,
}

/// Measures a text in motion that starts `start` frames into a round of the sample places.
/// `advance` moves the text or the camera to where it is in a frame.
fn trail(
    text: &TextInWorld,
    start: u32,
    advance: &impl Fn(&mut Stage, Entity, u32),
) -> Option<Trail> {
    let mut stage = stage()?;
    let entity = stage.add(text.clone(), Transform::default());
    advance(&mut stage, entity, 0);
    stage
        .renderer
        .run(STARTS + start)
        .expect("frames should render");
    for frame in 1..FRAMES {
        advance(&mut stage, entity, frame);
        stage.renderer.run(1).expect("a frame should render");
    }
    advance(&mut stage, entity, FRAMES);
    let moving = stage.light();
    stage.renderer.run(32).expect("frames should render");
    let still = stage.light();
    // The wall reflects a little of the light that is everywhere.
    assert!(stage.renderer.world_mut().despawn(entity));
    stage.renderer.run(16).expect("frames should render");
    let wall = stage.light();

    let wanted = |x: u32, y: u32| still.at(x, y) - wall.at(x, y);
    let (mut behind, mut lost, mut all, mut more) = (0.0, 0.0, 0.0, 0.0);
    for y in 1..HEIGHT - 1 {
        for x in 1..WIDTH - 1 {
            let seen = moving.at(x, y) - wall.at(x, y);
            let around = (0..9).map(|i| wanted(x + i % 3 - 1, y + i / 3 - 1));
            if around.fold(0.0, f32::max) < 0.01 {
                behind += seen.abs();
            }
            lost += (wanted(x, y) - seen).max(0.0);
            all += wanted(x, y);
            more += seen - wanted(x, y);
        }
    }
    Some(Trail {
        behind: behind / all,
        lost: lost / all,
        more: more / all,
    })
}

/// Checks the light of a text in motion, at the worst of the first `starts` starts. When the
/// pass does not draw the motion, the smoothing takes a black wall for the past of the letters,
/// and 0.19 to 0.34 of their light is lost.
///
/// Light behind the text or missing in it is a trail. Over all starts at most 0.009 is behind,
/// when the camera moves, as the wall then reflects another part of the sky, and 0.067 is lost.
///
/// How much light one frame has in all depends on the start (#1464). For the text that moves to
/// the side it is 0.036 to 0.107 more than at rest on the software driver, and 0.037 to 0.104 on
/// an Apple M5 and an RTX 2080 SUPER. With the fixed order of the sample places before ADR-0186
/// it was 0.033 to 0.108 on all three. The limit is just above both. It says that this does not
/// get worse, and not that it is right.
fn check(name: &str, text: &TextInWorld, starts: u32, advance: impl Fn(&mut Stage, Entity, u32)) {
    let (mut behind, mut lost, mut more) = (0.0_f32, 0.0_f32, 0.0_f32);
    for start in 0..starts {
        let one = require_gpu!(trail(text, start, &advance));
        println!(
            "{name}, start {start}: {} behind, {} lost, {} more",
            one.behind, one.lost, one.more
        );
        behind = behind.max(one.behind);
        lost = lost.max(one.lost);
        more = more.max(one.more.abs());
    }
    assert!(behind < 0.01, "{name}: {behind} of the light is behind");
    assert!(lost < 0.08, "{name}: {lost} of the light is lost");
    assert!(
        more < 0.12,
        "{name}: {more} more or less light than at rest"
    );
}

/// How far something moves in a frame: 2.3 pixels.
fn step() -> f32 {
    2.3 / pixels_at(DISTANCE)
}

fn to_the_side(stage: &mut Stage, text: Entity, frame: u32) {
    let x = (frame as f32 - FRAMES as f32) * step();
    place(
        stage,
        text,
        Transform::from_position(Vec3::new(x, 0.0, 0.0)),
    );
}

fn place(stage: &mut Stage, text: Entity, transform: Transform) {
    let world = stage.renderer.world_mut();
    *world.get_mut::<Transform>(text).expect("the text") = transform;
}

#[test]
fn req_text_006_7_a_text_that_moves_leaves_no_trail() {
    check_texts_that_move(1);
}

/// Every start takes minutes on a software driver: `scripts/full_tests_part.sh` names this test.
#[test]
fn req_text_006_7_a_text_that_moves_leaves_no_trail_from_every_start() {
    check_texts_that_move(STARTS);
}

#[test]
fn req_text_006_7_a_text_that_follows_the_camera_leaves_no_trail() {
    check_texts_that_follow_the_camera(1);
}

/// Slow, as the one above.
#[test]
fn req_text_006_7_a_text_that_follows_the_camera_leaves_no_trail_from_every_start() {
    check_texts_that_follow_the_camera(STARTS);
}

fn check_texts_that_move(starts: u32) {
    let text = white("Moving", 0.8);
    check("to the side", &text, starts, to_the_side);
    check("turning", &text, starts, |stage, text, frame| {
        let turned = Quat::from_rotation_z((frame as f32 - 20.0) * 0.02);
        place(stage, text, Transform::default().with_rotation(turned));
    });
    let outlined = TextLook::new(0.8).with_outline(0.05, [0.0, 0.5, 0.0, 1.0]);
    let outlined = text.clone().with_look(outlined);
    check("with an outline", &outlined, starts, to_the_side);
    check("over objects", &text.over_objects(), starts, to_the_side);
}

/// The engine turns and scales these texts itself when the camera moves. Two of them also move to
/// the side, as they would stay at the middle of the picture otherwise.
fn check_texts_that_follow_the_camera(starts: u32) {
    let around = |stage: &mut Stage, frame: u32| {
        let turned = Quat::from_rotation_y((frame as f32 - FRAMES as f32) * 0.02);
        stage.look_from(turned * Vec3::new(0.0, 0.0, DISTANCE));
    };
    let nearer = |stage: &mut Stage, frame: u32| {
        stage.look_from(Vec3::new(0.0, 0.0, DISTANCE + 2.0 - frame as f32 * 0.1));
    };
    let text = white("Moving", 0.8);
    check("standing still", &text, starts, |stage, _, frame| {
        around(stage, frame);
    });
    check(
        "facing",
        &text.clone().facing_camera(),
        starts,
        |stage, text, frame| {
            around(stage, frame);
            to_the_side(stage, text, frame);
        },
    );
    let on_screen = white("Moving", 40.0).sized_on_screen();
    check("of one size", &on_screen, starts, |stage, text, frame| {
        nearer(stage, frame);
        to_the_side(stage, text, frame);
    });
}
