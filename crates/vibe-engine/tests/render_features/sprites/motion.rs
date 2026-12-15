//! Temporal anti-aliasing and sprites that move (REQ-RND-045, criterion 6), also while the
//! camera turns around one that faces it (REQ-RND-068, criterion 5).

use super::stage::*;
use crate::common::*;
use image::Rgba32FImage;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{Mesh, RenderConfig, Smoothing, Sprite, SpriteFacing};

/// How many frames a sprite moves.
const FRAMES: u32 = 20;

/// A picture of thin lines in front of a black wall that stands still. Nothing but the sprite
/// itself can tell how it moves.
fn stage(view: View) -> Option<Stage> {
    let lines = picture(33, 33, |x, y| {
        let is_line = x % 8 == 0 || y % 8 == 0;
        [255, 255, 255, if is_line { 255 } else { 0 }]
    });
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..plain()
    };
    let mut stage = Stage::with(view, &[("lines.png", lines)], &config)?;
    let wall = Transform {
        position: Vec3::new(0.0, 0.0, -20.0),
        scale: Vec3::new(900.0, 900.0, 2.0),
        ..Default::default()
    };
    let world = stage.renderer.world_mut();
    world.spawn((wall, Mesh::cube(), matte(0.0, 0.0, 0.0)));
    Some(stage)
}

fn light_of(stage: &mut Stage) -> Rgba32FImage {
    stage.renderer.render_hdr(1).expect("a frame should render")
}

/// The light that a moving sprite leaves where it is not, and the light that it lacks where it
/// is, as parts of the light that it has when it stands still at the end. `step` moves the
/// sprite or the camera to a frame, from 0 to [`FRAMES`].
fn trail(view: View, sprite: Sprite, step: impl Fn(&mut Stage, Entity, f32)) -> Option<(f32, f32)> {
    let mut stage = stage(view)?;
    let entity: Entity = stage.add(sprite, Transform::default());
    step(&mut stage, entity, 0.0);
    stage.renderer.run(16).expect("frames should render");
    let mut moving = None;
    for frame in 1..=FRAMES {
        step(&mut stage, entity, frame as f32);
        moving = Some(light_of(&mut stage));
    }
    let moving = moving?;
    stage.renderer.run(32).expect("frames should render");
    let still = light_of(&mut stage);
    assert!(stage.renderer.world_mut().despawn(entity));
    stage.renderer.run(16).expect("frames should render");
    let wall = light_of(&mut stage);

    let seen =
        |picture: &Rgba32FImage, x, y| picture.get_pixel(x, y).0[1] - wall.get_pixel(x, y).0[1];
    let (mut behind, mut lost, mut all) = (0.0, 0.0, 0.0);
    for (x, y) in (1..HEIGHT - 1).flat_map(|y| (1..WIDTH - 1).map(move |x| (x, y))) {
        let around = (0..9).map(|i| seen(&still, x + i % 3 - 1, y + i / 3 - 1));
        if around.fold(0.0, f32::max) < 0.01 {
            behind += seen(&moving, x, y).abs();
        }
        lost += (seen(&still, x, y) - seen(&moving, x, y)).max(0.0);
        all += seen(&still, x, y);
    }
    assert!(all > 300.0, "the lines are seen: {all}");
    Some((behind / all, lost / all))
}

#[test]
fn req_rnd_045_a_sprite_that_moves_leaves_no_trail() {
    type Place = fn(f32) -> Transform;
    let ways: [(&str, Place); 2] = [
        ("to the side", |frame| at((frame - 20.0) * 2.3, 0.0, 0.0)),
        ("turning", |frame| {
            let angle = (frame - 20.0) * 0.04;
            at(20.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(angle))
        }),
    ];
    for view in VIEWS {
        for (name, place) in ways {
            let moved = |stage: &mut Stage, entity: Entity, frame: f32| {
                let world = stage.renderer.world_mut();
                *world.get_mut::<Transform>(entity).expect("the sprite") = place(frame);
            };
            let (behind, lost) = require_gpu!(trail(view, lines(), moved));
            println!("{view:?}, {name}: {behind} behind, {lost} lost");
            assert!(behind < 0.01, "{view:?}, {name}: {behind} is behind");
            // Measured: 0.05, and 0.5 when the pass does not draw the motion.
            assert!(lost < 0.15, "{view:?}, {name}: {lost} is lost");
        }
    }
}

fn lines() -> Sprite {
    Sprite::new("lines.png").with_pixels_per_unit(0.7)
}

/// Moves the camera around the sprite, which stays in the middle of the screen. With
/// `turned_by_game`, the game turns the sprite to the camera itself.
fn around(view: View, turned_by_game: bool) -> impl Fn(&mut Stage, Entity, f32) {
    move |stage, entity, frame| {
        let turn = Quat::from_rotation_y((frame - FRAMES as f32) * 0.03);
        stage.renderer.move_camera(turn * view.eye(), turn);
        if turned_by_game {
            let world = stage.renderer.world_mut();
            let place = world.get_mut::<Transform>(entity);
            place.expect("the sprite").rotation = turn;
        }
    }
}

// REQ-RND-068, criterion 5
#[test]
fn req_rnd_068_a_sprite_that_faces_the_camera_leaves_no_trail() {
    for view in VIEWS {
        let by_game = require_gpu!(trail(view, lines(), around(view, true)));
        for facing in [SpriteFacing::Camera, SpriteFacing::CameraUpright] {
            let sprite = lines().with_facing(facing);
            let (behind, lost) = require_gpu!(trail(view, sprite, around(view, false)));
            println!("{view:?}, {facing:?}: {behind} behind, {lost} lost; by the game {by_game:?}");
            // Measured: 0.017 to 0.019 behind, also by the game, as the camera turns; 0.047
            // lost, and 0.075 when the place before is turned with the axes of this frame.
            assert!(behind < 0.03, "{view:?}, {facing:?}: {behind} is behind");
            assert!(
                (behind - by_game.0).abs() < 0.002,
                "{view:?}, {facing:?}: {behind}"
            );
            assert!(
                (lost - by_game.1).abs() < 0.01,
                "{view:?}, {facing:?}: {lost} is lost"
            );
        }
    }
}
