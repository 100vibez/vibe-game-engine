//! What layers that follow the camera cost (REQ-RND-070, criteria 5 and 10).

use std::time::Instant;

use super::parallax::look_from;
use super::stage::*;
use super::tiles::{files, layer};
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{Camera, PictureRect, RenderConfig, Smoothing, Sprite};
use vibe_engine::Parallax;

/// The text of a map whose every tile is cell 0.
fn map(columns: u32, rows: u32) -> String {
    let row = vec!["0"; columns as usize].join(" ");
    vec![row; rows as usize].join("\n")
}

fn counts(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame should render");
    renderer.frame_counts()
}

fn made(counts: &FrameCounts) -> u64 {
    counts.buffers + counts.textures + counts.bind_groups + counts.pipelines
}

/// What the frames send in which the camera moves, with a tile layer of 3 x 2 blocks that
/// follows it by `factor`.
fn sent_while_the_camera_moves(factor: f32, smoothing: Smoothing) -> Option<Vec<FrameCounts>> {
    let config = RenderConfig {
        smoothing,
        ..plain()
    };
    let mut stage = Stage::with(View::Flat, &files(&map(48, 32)), &config)?;
    let place = at(-96.0, 64.0, 0.0);
    let follows = Parallax::new([factor, factor]);
    stage
        .renderer
        .world_mut()
        .spawn((layer(4.0), place, follows));
    stage.renderer.run(3).expect("frames should render");
    let frames = (1..=4).map(|frame| {
        look_from(&mut stage, View::Flat, [frame as f32 * 3.0, frame as f32]);
        counts(&mut stage.renderer)
    });
    Some(frames.collect())
}

// REQ-RND-070, criterion 5
#[test]
fn req_rnd_070_a_camera_that_moves_sends_no_rows_of_a_tile_layer() {
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        let in_world = require_gpu!(sent_while_the_camera_moves(1.0, smoothing));
        let half = sent_while_the_camera_moves(0.5, smoothing).expect("a GPU");
        for (frame, (half, in_world)) in half.iter().zip(&in_world).enumerate() {
            let what = format!("{smoothing:?}, frame {frame}");
            // Only the shift: two of at most 256 bytes, the alignment of an offset.
            let more = half.uploaded_bytes - in_world.uploaded_bytes;
            assert!(more <= 2 * 256, "{what}: {more} bytes more");
            assert_eq!(
                (made(half), half.draw_calls),
                (0, in_world.draw_calls),
                "{what}"
            );
        }
    }
}

/// The median time of a frame until the GPU has finished it, in milliseconds.
fn median_ms(stage: &mut Stage, mut step: impl FnMut(&mut Stage, u32)) -> f64 {
    let mut times = Vec::new();
    for frame in 0..60 {
        step(stage, frame);
        let start = Instant::now();
        stage.renderer.run(1).expect("a frame should render");
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// The bytes that the frame after the measured ones sends.
fn sent_by(stage: &mut Stage, mut step: impl FnMut(&mut Stage, u32)) -> u64 {
    step(stage, 60);
    counts(&mut stage.renderer).uploaded_bytes
}

/// Moves the camera by a part of a unit in each frame.
fn camera_moves(stage: &mut Stage, frame: u32) {
    look_from(stage, View::Flat, [frame as f32 * 1.7, frame as f32 * 0.3]);
}

fn set_place(stage: &mut Stage, entity: Entity, place: Transform) {
    let world = stage.renderer.world_mut();
    *world.get_mut::<Transform>(entity).expect("a transform") = place;
}

/// A map of 256 x 256 tiles, in a view of 270 units, as in `time_of_a_large_map`.
fn large_map() -> Option<(Stage, Entity)> {
    let mut stage = Stage::new(View::Flat, &files(&map(256, 256)))?;
    let world = stage.renderer.world_mut();
    let camera = Camera::orthographic(270.0, 0.1, 1000.0);
    let mut cameras = world.query::<&mut Camera>();
    cameras
        .iter_mut(world)
        .for_each(|mut known| *known = camera.clone());
    let entity = stage
        .renderer
        .world_mut()
        .spawn((layer(4.0), at(-512.0, 512.0, 0.0)));
    stage.renderer.run(3).expect("frames should render");
    Some((stage, entity))
}

/// 1,000 sprites of 8 x 8 units in a grid over the view, all under one entity.
fn many_sprites() -> Option<(Stage, Entity)> {
    let mut stage = Stage::new(View::Flat, &files("0"))?;
    let world = stage.renderer.world_mut();
    let root = world.spawn(Transform::default());
    let sprite = Sprite::new(super::tiles::PICTURE[0])
        .with_rect(PictureRect::new(8, 0, 8, 8))
        .with_pixels_per_unit(1.0);
    for index in 0..1000 {
        let (x, y) = (
            (index % 40) as f32 * 12.0 - 240.0,
            (index / 40) as f32 * 10.0 - 125.0,
        );
        let entity = world.spawn((sprite.clone(), at(x, y, 0.0)));
        world.set_parent(entity, root).expect("a parent");
    }
    stage.renderer.run(3).expect("frames should render");
    Some((stage, root))
}

/// How long frames take in which the camera moves, with a layer that follows it, beside the
/// same frames without it and with what the other way to draw it would cost. A measurement, not
/// a check. Run it with `cargo test -p vibe-engine --all-features --test render_features --
/// --ignored --nocapture layers_that_follow`.
#[test]
#[ignore = "a measurement"]
fn time_of_layers_that_follow_the_camera() {
    let (mut stage, entity) = require_gpu!(large_map());
    let still = median_ms(&mut stage, |_, _| ());
    let moving = median_ms(&mut stage, camera_moves);
    stage
        .renderer
        .world_mut()
        .insert(entity, Parallax::new([0.5, 0.5]));
    let following = median_ms(&mut stage, camera_moves);
    let sent = sent_by(&mut stage, camera_moves);
    // Shifted where the rows are made, the layer would be made again in each frame, as one
    // that the game moves.
    stage.renderer.world_mut().remove::<Parallax>(entity);
    let move_both = |stage: &mut Stage, frame: u32| {
        camera_moves(stage, frame);
        let shift = [frame as f32 * 0.85, frame as f32 * 0.15];
        set_place(stage, entity, at(-512.0 + shift[0], 512.0 + shift[1], 0.0));
    };
    let moved_layer = median_ms(&mut stage, move_both);
    let sent_moved = sent_by(&mut stage, move_both);
    println!(
        "a map of 256 x 256 tiles: still {still:.3} ms, the camera moves {moving:.3} ms, with \
         the layer at 0.5 {following:.3} ms ({sent} bytes sent), the layer moved as it would be \
         where its rows are made {moved_layer:.3} ms ({sent_moved} bytes sent)"
    );

    let (mut stage, root) = many_sprites().expect("a GPU");
    let still = median_ms(&mut stage, |_, _| ());
    let moving = median_ms(&mut stage, camera_moves);
    let sent = sent_by(&mut stage, camera_moves);
    stage
        .renderer
        .world_mut()
        .insert(root, Parallax::new([0.5, 0.5]));
    let following = median_ms(&mut stage, camera_moves);
    let sent_following = sent_by(&mut stage, camera_moves);
    println!(
        "1,000 sprites: still {still:.3} ms, the camera moves {moving:.3} ms ({sent} bytes \
         sent), the sprites at 0.5 {following:.3} ms ({sent_following} bytes sent)"
    );
}
