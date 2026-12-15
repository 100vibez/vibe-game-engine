//! What sprites cost (REQ-RND-045, criteria 3 to 5). A game without one pays nothing.

use super::stage::*;
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{PictureRect, RenderConfig, Smoothing, Sprite};

const PASS: &str = "sprites";
/// The bytes of a sprite in the buffer.
const ROW: u64 = 72;

fn counts(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame should render");
    renderer.frame_counts()
}

fn has_pass(renderer: &mut HeadlessRenderer) -> bool {
    let passes = renderer.measure_passes().expect("a frame should render");
    passes.iter().any(|pass| pass.name == PASS)
}

fn stage(smoothing: Smoothing) -> Option<Stage> {
    let red = picture(8, 8, |_, _| [255, 0, 0, 255]);
    let blue = picture(8, 8, |_, _| [0, 0, 255, 255]);
    let config = RenderConfig {
        smoothing,
        ..plain()
    };
    Stage::with(View::Flat, &[("red.png", red), ("blue.png", blue)], &config)
}

// REQ-RND-045, criterion 4
#[test]
fn req_rnd_045_a_world_without_a_sprite_has_no_work_for_it() {
    let mut without = require_gpu!(stage(Smoothing::Temporal));
    let mut hidden = require_gpu!(stage(Smoothing::Temporal));
    let invisible = Sprite {
        visible: false,
        ..Sprite::new("red.png")
    };
    hidden.add(invisible, Transform::default());
    hidden.add(
        Sprite::new("red.png").with_pixels_per_unit(0.0),
        Transform::default(),
    );
    for frame in 0..4 {
        let without = counts(&mut without.renderer);
        assert_eq!(without, counts(&mut hidden.renderer), "frame {frame}");
    }
    assert!(!has_pass(&mut without.renderer) && !has_pass(&mut hidden.renderer));
}

/// Changes a component of an entity, and returns the counts of the next frame.
fn change<T: vibe_engine::ecs::Component>(
    stage: &mut Stage,
    entity: Entity,
    change: impl FnOnce(&mut T),
) -> FrameCounts {
    let world = stage.renderer.world_mut();
    change(&mut world.get_mut::<T>(entity).expect("the sprite"));
    counts(&mut stage.renderer)
}

// REQ-RND-045, criteria 3 and 5; REQ-RND-067, criteria 2 and 3
#[test]
fn req_rnd_045_neighbours_are_one_draw_call_and_nothing_is_sent_twice() {
    let mut stage = require_gpu!(stage(Smoothing::None));
    stage.renderer.run(3).expect("frames should render");
    let without = counts(&mut stage.renderer);
    let mut add = |picture: &str, z| {
        let sprite = Sprite::new(picture).with_pixels_per_unit(1.0);
        stage.add(sprite, at(z * 10.0, 0.0, z))
    };
    // From the back to the front: ten red ones, one blue, ten red ones. Two pictures are one
    // draw call.
    let first = add("red.png", -20.0);
    (1..10).for_each(|z| _ = add("red.png", z as f32 - 20.0));
    add("blue.png", -10.0);
    (1..=10).for_each(|z| _ = add("red.png", z as f32 - 10.0));
    stage.renderer.run(3).expect("frames should render");
    assert!(has_pass(&mut stage.renderer));

    let with = counts(&mut stage.renderer);
    assert_eq!(with.draw_calls, without.draw_calls + 1);
    assert_eq!(with.triangles, without.triangles + 2 * 21);
    assert_eq!(with.uploaded_bytes, without.uploaded_bytes);
    let made = |counts: &FrameCounts| {
        let groups = counts.bind_groups + counts.pipelines;
        counts.buffers + counts.textures + groups
    };
    assert_eq!(made(&with), 0);

    // A sprite that moves, and one that shows another part, send their own row and make
    // nothing.
    let moved = change::<Transform>(&mut stage, first, |place| place.position.y += 5.0);
    let part = change::<Sprite>(&mut stage, first, |sprite| {
        sprite.rect = Some(PictureRect::new(4, 4, 4, 4));
    });
    for counts in [&moved, &part] {
        assert_eq!(counts.uploaded_bytes, without.uploaded_bytes + ROW);
        assert_eq!((made(counts), counts.draw_calls), (0, with.draw_calls));
    }

    // One that is hidden and shown again makes nothing either, also when it is the only one.
    let world = stage.renderer.world_mut();
    let others: Vec<Entity> = world
        .query::<(Entity, &Sprite)>()
        .iter(world)
        .map(|(e, _)| e)
        .collect();
    for entity in others.into_iter().filter(|entity| *entity != first) {
        assert!(stage.renderer.world_mut().despawn(entity));
    }
    for visible in [false, false, true] {
        let counts = change::<Sprite>(&mut stage, first, |sprite| sprite.visible = visible);
        assert_eq!(made(&counts), 0, "visible: {visible}");
    }
    // After the last one, only the empty pass is left.
    stage.renderer.world_mut().despawn(first);
    stage.renderer.run(1).expect("a frame should render");
    assert_eq!(counts(&mut stage.renderer), without);
}

/// How long a frame takes to read and to sort sprites that all move, next to a frame without
/// them. A measurement, not a check. Run it with `cargo test --release -p vibe-engine
/// --all-features --test render_features -- --ignored --nocapture ten_thousand`.
#[test]
#[ignore = "a measurement"]
fn time_of_ten_thousand_moving_sprites() {
    let mut stage = require_gpu!(stage(Smoothing::None));
    stage.renderer.set_measuring(true);
    let empty = median_times(&mut stage, |_, _| ());
    let sprites: Vec<Entity> = (0..10_000u32)
        .map(|index| {
            let picture = if index % 2 == 0 {
                "red.png"
            } else {
                "blue.png"
            };
            stage.add(Sprite::new(picture), place(index, 0))
        })
        .collect();
    let moving = median_times(&mut stage, |stage, frame| {
        let world = stage.renderer.world_mut();
        for (index, entity) in (0..).zip(&sprites) {
            *world.get_mut::<Transform>(*entity).expect("the sprite") = place(index, frame);
        }
    });
    for (name, (empty, moving)) in ["read", "prepare"]
        .iter()
        .zip(empty.into_iter().zip(moving))
    {
        println!("{name}: {empty:.3} ms without, {moving:.3} ms with 10000 sprites");
    }
}

/// Another place and another depth in every frame.
fn place(index: u32, frame: u32) -> Transform {
    let mixed = |factor: u32| (index.wrapping_mul(factor).wrapping_add(frame * 7) % 997) as f32;
    at(
        mixed(37) * 0.4 - 200.0,
        mixed(101) * 0.2 - 100.0,
        mixed(211) * 0.05,
    )
}

/// The median times of reading the world and of preparing the frame, in milliseconds.
fn median_times(stage: &mut Stage, mut step: impl FnMut(&mut Stage, u32)) -> [f64; 2] {
    let mut times = [Vec::new(), Vec::new()];
    for frame in 0..120 {
        step(stage, frame);
        stage.renderer.run(1).expect("a frame should render");
        let Some(report) = stage.renderer.frame_times().filter(|_| frame > 20) else {
            continue;
        };
        for (times, step) in times.iter_mut().zip(&report.steps) {
            times.push(step.cpu.as_secs_f64() * 1000.0);
        }
    }
    times.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    })
}
