//! What layers of tile maps cost (REQ-RND-058, criteria 4, 5, 7 and 8).

use std::time::Instant;

use super::stage::*;
use super::tiles::{add_layer, files, layer};
use crate::common::*;
use vibe_engine::assets::Tile;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{Camera, RenderConfig, Smoothing};
use vibe_engine::TileLayer;

/// The bytes of a tile in a block.
const ROW: u64 = 68;
/// The tiles of a block in each direction.
const BLOCK: u32 = 16;

fn counts(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame should render");
    renderer.frame_counts()
}

/// The text of a map whose every tile is cell 0.
fn map(columns: u32, rows: u32) -> String {
    let row = vec!["0"; columns as usize].join(" ");
    vec![row; rows as usize].join("\n")
}

fn made(counts: &FrameCounts) -> u64 {
    counts.buffers + counts.textures + counts.bind_groups + counts.pipelines
}

fn stage(tiles: &str, smoothing: Smoothing) -> Option<Stage> {
    let config = RenderConfig {
        smoothing,
        ..plain()
    };
    Stage::with(View::Flat, &files(tiles), &config)
}

fn set_tile(stage: &mut Stage, entity: Entity, [column, row]: [u32; 2], tile: Option<Tile>) {
    let world = stage.renderer.world_mut();
    let mut layer = world.get_mut::<TileLayer>(entity).expect("a layer");
    layer.set_tile(column, row, tile);
}

// REQ-RND-058, criterion 7
#[test]
fn req_rnd_058_a_world_without_a_layer_has_no_work_for_it() {
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        let mut without = require_gpu!(stage("0", smoothing));
        let mut hidden = require_gpu!(stage("0", smoothing));
        let mut invisible = layer(8.0);
        invisible.visible = false;
        add_layer(&mut hidden, invisible, Transform::default());
        let missing = TileLayer::new("nowhere.vtiles", "tiles.vsheet");
        add_layer(&mut hidden, missing, Transform::default());
        for frame in 0..3 {
            let without = counts(&mut without.renderer);
            assert_eq!(without, counts(&mut hidden.renderer), "frame {frame}");
        }
    }
}

// REQ-RND-058, criteria 4 and 5
#[test]
fn req_rnd_058_a_block_is_one_draw_call_and_a_changed_tile_sends_its_block_only() {
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        let mut stage = require_gpu!(stage(&map(48, 32), smoothing));
        stage.renderer.run(3).expect("frames should render");
        let without = counts(&mut stage.renderer);
        // 48 x 32 tiles of 4 units: 3 x 2 blocks, all in the view.
        let entity = add_layer(&mut stage, layer(4.0), at(-96.0, 64.0, 0.0));
        stage.renderer.run(3).expect("frames should render");
        let with = counts(&mut stage.renderer);
        assert_eq!(with.draw_calls, without.draw_calls + 6, "{smoothing:?}");
        assert_eq!(with.triangles, without.triangles + 2 * 48 * 32);
        // A frame after the first sends only the views of the pass, as with sprites alone.
        let still = counts(&mut stage.renderer);
        assert_eq!(
            (still.uploaded_bytes, made(&with)),
            (with.uploaded_bytes, 0)
        );

        // Another cell is the same number of rows in the same buffer.
        set_tile(&mut stage, entity, [20, 3], Some(Tile::new(2)));
        let changed = counts(&mut stage.renderer);
        let block = u64::from(BLOCK * BLOCK) * ROW;
        assert_eq!(changed.uploaded_bytes, still.uploaded_bytes + block);
        assert_eq!((made(&changed), changed.draw_calls), (0, with.draw_calls));
        let new_tile = [-96.0 + 82.0, 64.0 - 14.0];
        stage.shoot().shows(new_tile, BLUE, "the new tile");
        // No tile is one row less, in a new buffer.
        set_tile(&mut stage, entity, [20, 4], None);
        let fewer = counts(&mut stage.renderer);
        assert_eq!(fewer.uploaded_bytes, still.uploaded_bytes + block - ROW);
        assert_eq!(fewer.buffers, 1);
        let after = counts(&mut stage.renderer);
        assert_eq!(after.uploaded_bytes, still.uploaded_bytes);
    }
}

// REQ-RND-058, criterion 5
#[test]
fn req_rnd_058_only_the_blocks_in_the_view_are_drawn() {
    let mut stage = require_gpu!(stage(&map(256, 256), Smoothing::None));
    stage.renderer.run(1).expect("frames should render");
    let without = counts(&mut stage.renderer);
    // 1024 x 1024 units around the middle of the view of 480 x 270: blocks of 64 units, of
    // which 8 columns and 6 rows reach into it.
    add_layer(&mut stage, layer(4.0), at(-512.0, 512.0, 0.0));
    stage.renderer.run(1).expect("frames should render");
    let with = counts(&mut stage.renderer);
    assert_eq!(with.draw_calls, without.draw_calls + 8 * 6);
    let tiles = u64::from(8 * 6 * BLOCK * BLOCK);
    assert_eq!(with.triangles, without.triangles + 2 * tiles);
}

/// How long a large map takes to be made, to be drawn and to change one tile. A measurement,
/// not a check. Run it with `cargo test --release -p vibe-engine --all-features --test
/// render_features -- --ignored --nocapture large_map`.
#[test]
#[ignore = "a measurement"]
fn time_of_a_large_map() {
    for height in [270.0, 1024.0] {
        let mut stage = require_gpu!(stage(&map(256, 256), Smoothing::None));
        let camera = Camera::orthographic(height, 0.1, 1000.0);
        let world = stage.renderer.world_mut();
        let mut cameras = world.query::<&mut Camera>();
        cameras
            .iter_mut(world)
            .for_each(|mut known| *known = camera.clone());
        stage.renderer.run(3).expect("frames should render");
        let empty = median_ms(&mut stage, |_, _| ());
        let start = Instant::now();
        let entity = add_layer(&mut stage, layer(4.0), at(-512.0, 512.0, 0.0));
        stage.renderer.run(1).expect("a frame should render");
        let first = start.elapsed().as_secs_f64() * 1000.0;
        let still = median_ms(&mut stage, |_, _| ());
        let changing = median_ms(&mut stage, |stage, frame| {
            let place = [frame * 7 % 256, frame * 13 % 256];
            set_tile(stage, entity, place, Some(Tile::new(frame % 3)));
        });
        let blocks = counts(&mut stage.renderer).draw_calls;
        println!(
            "view of {height} units, {blocks} draw calls: without {empty:.3} ms, first frame \
             {first:.3} ms, still {still:.3} ms, one tile changed in each frame {changing:.3} ms"
        );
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
