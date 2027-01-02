//! The colliders that the engine makes of a terrain (REQ-PHYS-046, criterion 9): one for each
//! spacing, the wider one cut out where the finer one has the ground, both at the heights of
//! the posts, and gone with the terrain.

#[path = "render_features/terrain/folder.rs"]
mod folder;

use folder::{Ground, CELLS, SPACING};
use vibe_engine::core::{App, Clock, CorePlugin, FixedTime, Transform};
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::physics::prelude::*;
use vibe_engine::{Terrain, TerrainPlugin};

/// A height for each fine post with no order in it, from 4 m to 5 m: the wide posts around
/// a fine post say nothing about its height.
fn rough(x: f32, z: f32) -> f32 {
    let (i, j) = ((x * 2.0).round() as i32, (z * 2.0).round() as i32);
    let mixed = (i.wrapping_mul(73_856_093) ^ j.wrapping_mul(19_349_663)) as u32;
    4.0 + (mixed.wrapping_mul(2_654_435_761) >> 16) as f32 / 65_536.0
}

/// The height that the folder holds for a place: a whole number of steps of 1 mm, rounded
/// as the writer of the folder rounds it.
fn written(x: f32, z: f32) -> f32 {
    (rough(x, z) / 0.001).round() * 0.001
}

fn steps(app: &mut App, count: u32) {
    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..count {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }
}

/// A world with physics and a terrain: wide tiles over 128 m by 128 m, and fine tiles over
/// the part from 0 m to 64 m along x and from 32 m to 96 m along z.
fn world(name: &str) -> (App, Entity) {
    world_with(name, 1)
}

/// The same with a collider of every `step`th fine post.
fn world_with(name: &str, step: u32) -> (App, Entity) {
    let ground = Ground {
        fine: Ground::tiles(0..8, 4..12),
        wide: Ground::tiles(0..4, 0..4),
        height: rough,
        colour: [128, 128, 128],
        road: None,
    };
    let folder = ground.write(name);
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app.add_plugin(TerrainPlugin);
    let terrain = app.world_mut().spawn((
        Transform::IDENTITY,
        Terrain::new(folder).with_collider_step(step),
    ));
    steps(&mut app, 2);
    (app, terrain)
}

fn grounds(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Collider)>();
    query.iter(world).map(|(entity, _)| entity).collect()
}

/// What a ray straight down finds at a place: the entity and the height.
fn under(app: &App, x: f32, z: f32) -> (Entity, f32) {
    let physics = app.world().resource::<PhysicsWorld>();
    let hit = physics.ray_cast(Vec3::new(x, 50.0, z), Vec3::NEG_Y, 100.0, true);
    let hit = hit.unwrap_or_else(|| panic!("no ground at {x}, {z}"));
    (hit.entity, hit.point.y)
}

#[test]
fn req_phys_046_a_terrain_has_one_collider_for_each_spacing_at_the_heights_of_its_posts() {
    let (mut app, _) = world("colliders");
    let made = grounds(&mut app);
    assert_eq!(made.len(), 2, "one collider for each spacing");
    // Fine posts inside the fine tiles, most of them between the wide posts: were the wide
    // collider not cut out there, it would lie over about half of them.
    let mut fine = Vec::new();
    for post in 0..120 * 120 {
        let (x, z) = (
            2.0 + (post % 120) as f32 * SPACING,
            34.0 + (post / 120) as f32 * SPACING,
        );
        let (entity, height) = under(&app, x, z);
        assert!(
            (height - written(x, z)).abs() < 2e-4,
            "the fine post at {x}, {z}: {height} for {}",
            written(x, z)
        );
        fine.push(entity);
    }
    // Wide posts where the terrain has no fine tile.
    let wide_spacing = SPACING * 4.0;
    let mut wide = Vec::new();
    for post in 0..30 * 14 {
        let (x, z) = (
            66.0 + (post % 30) as f32 * wide_spacing,
            2.0 + (post / 30) as f32 * wide_spacing,
        );
        let (entity, height) = under(&app, x, z);
        assert!(
            (height - written(x, z)).abs() < 2e-4,
            "the wide post at {x}, {z}: {height} for {}",
            written(x, z)
        );
        wide.push(entity);
    }
    assert!(fine.iter().all(|entity| *entity == fine[0]));
    assert!(wide.iter().all(|entity| *entity == wide[0]));
    assert_ne!(fine[0], wide[0], "each spacing has its own collider");
    // A tile of the test has this many cells; the ground ends where its tiles end.
    let end = 4.0 * CELLS as f32 * wide_spacing;
    let physics = app.world().resource::<PhysicsWorld>();
    let beside = Vec3::new(end + 1.0, 50.0, 20.0);
    assert!(physics.ray_cast(beside, Vec3::NEG_Y, 100.0, true).is_none());
}

#[test]
fn req_phys_046_a_ray_finds_the_ground_of_a_terrain_at_every_post() {
    // Three fine tiles a side under one wide tile, level at 5 m: 48 cells, which is no
    // power of two. The case of the review of pull request 1730: 984 of these 2,209 rays
    // found no ground, among them the one at (0.5, 7).
    let ground = Ground {
        fine: Ground::tiles(0..3, 0..3),
        wide: Ground::tiles(0..1, 0..1),
        height: |_, _| 5.0,
        colour: [128, 128, 128],
        road: None,
    };
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app.add_plugin(TerrainPlugin);
    app.world_mut()
        .spawn((Transform::IDENTITY, Terrain::new(ground.write("posts"))));
    steps(&mut app, 2);
    let physics = app.world().resource::<PhysicsWorld>();
    let mut missed = Vec::new();
    for post in 0..47 * 47 {
        let (x, z) = (
            0.5 + (post % 47) as f32 * SPACING,
            0.5 + (post / 47) as f32 * SPACING,
        );
        match physics.ray_cast(Vec3::new(x, 50.0, z), Vec3::NEG_Y, 100.0, true) {
            None => missed.push((x, z)),
            Some(hit) => assert!((hit.point.y - 5.0).abs() < 2e-4, "{x}, {z}: {hit:?}"),
        }
    }
    assert!(
        missed.is_empty(),
        "{} of 2,209 rays found no ground, the first at {:?}",
        missed.len(),
        missed.first()
    );
}

/// A folder of level ground at a height, four fine tiles under one wide tile.
fn level_at(name: &str, height: fn(f32, f32) -> f32) -> String {
    let ground = Ground {
        fine: Ground::tiles(0..2, 0..2),
        wide: Ground::tiles(0..1, 0..1),
        height,
        colour: [128, 128, 128],
        road: None,
    };
    ground.write(name)
}

#[test]
fn req_phys_046_the_world_of_physics_has_the_ground_in_the_update_that_names_it() {
    let (low, high) = (level_at("at-5", |_, _| 5.0), level_at("at-8", |_, _| 8.0));
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    app.add_plugin(TerrainPlugin);
    let terrain = app
        .world_mut()
        .spawn((Transform::IDENTITY, Terrain::new(low)));
    // Six updates with one step of physics each. Before the third the terrain names the
    // folder at 8 m, before the fifth it is gone. After each update a ray asks the world
    // of physics for the height in millimetres: it is that of the terrain as it is named.
    let mut found = Vec::new();
    for update in 1..=6 {
        if update == 3 {
            app.world_mut().insert(terrain, Terrain::new(high.clone()));
        }
        if update == 5 {
            app.world_mut().despawn(terrain);
        }
        steps(&mut app, 1);
        let physics = app.world().resource::<PhysicsWorld>();
        let hit = physics.ray_cast(Vec3::new(3.3, 50.0, 4.7), Vec3::NEG_Y, 100.0, true);
        found.push(hit.map(|hit| (hit.point.y * 1000.0).round() as i32));
        let colliders = grounds(&mut app).len();
        assert_eq!(colliders, if update < 5 { 2 } else { 0 }, "update {update}");
    }
    let named = [Some(5000), Some(5000), Some(8000), Some(8000), None, None];
    assert_eq!(found, named, "the height under a ray after each update");
}

#[test]
fn req_phys_046_the_colliders_of_a_terrain_go_with_it_and_a_folder_that_is_not_there_makes_none() {
    let (mut app, terrain) = world("gone");
    assert_eq!(grounds(&mut app).len(), 2);
    app.world_mut().despawn(terrain);
    steps(&mut app, 1);
    assert!(grounds(&mut app).is_empty(), "the colliders are gone");

    let missing = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-terrain");
    let named = Terrain::new(missing.to_string_lossy());
    app.world_mut().spawn((Transform::IDENTITY, named));
    steps(&mut app, 2);
    assert!(grounds(&mut app).is_empty(), "nothing is made of no folder");
}

#[test]
fn req_phys_046_a_game_can_give_the_collider_of_a_terrain_every_second_post() {
    let (mut app, terrain) = world_with("step", 2);
    assert_eq!(grounds(&mut app).len(), 2);
    // Along a row of posts that are kept: a kept post is at its height, and a post that is
    // left out lies on the line between its neighbours.
    let between = |app: &App, written_there: bool| {
        for post in 0..118 {
            let (x, z) = (2.0 + post as f32 * SPACING, 40.0);
            let kept = post % 2 == 0;
            let expected = if kept || written_there {
                written(x, z)
            } else {
                f32::midpoint(written(x - SPACING, z), written(x + SPACING, z))
            };
            let (_, height) = under(app, x, z);
            assert!(
                (height - expected).abs() < 2e-4,
                "the post at {x}, {z}: {height} for {expected}"
            );
        }
    };
    between(&app, false);
    // With another step the colliders are made again.
    let folder = app.world().get::<Terrain>(terrain).expect("named").clone();
    app.world_mut()
        .insert(terrain, folder.with_collider_step(1));
    steps(&mut app, 2);
    assert_eq!(grounds(&mut app).len(), 2);
    between(&app, true);
}

#[test]
fn req_phys_046_a_game_can_give_the_collider_of_a_terrain_every_fourth_post() {
    let (app, _) = world_with("step-4", 4);
    // Along two rows of posts that are kept: every fourth post is at its height, and the
    // three between two of them lie on the line between these, a quarter, a half and three
    // quarters along. The heights have no order from post to post, so a collider of every
    // post, or of every second, would not have them there.
    let mut off_the_folder = 0;
    for z in [40.0_f32, 42.0] {
        for post in 0..118 {
            let x = 2.0 + post as f32 * SPACING;
            let part = (post % 4) as f32 / 4.0;
            let first = x - (post % 4) as f32 * SPACING;
            let (from, to) = (written(first, z), written(first + 4.0 * SPACING, z));
            let expected = from + (to - from) * part;
            let (_, height) = under(&app, x, z);
            assert!(
                (height - expected).abs() < 2e-4,
                "the post at {x}, {z}: {height} for {expected}"
            );
            off_the_folder += u32::from((height - written(x, z)).abs() > 0.01);
        }
    }
    // What the folder holds for the posts that are left out is elsewhere: the lines above
    // are not the ground of every post.
    assert!(off_the_folder > 120, "{off_the_folder} of 236 posts");
}

/// Writes a folder with the header `terrain.json` as given and, for each tile of 16 cells
/// that is named by its level, column and row, level heights and a colour.
fn folder_of(name: &str, header: &str, tiles: &[(usize, i32, i32)]) -> String {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("terrain-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("terrain.json"), header).expect("the header");
    for (level, i, j) in tiles {
        for map in ["height", "colour"] {
            std::fs::create_dir_all(folder.join(format!("{map}/L{level}"))).expect("a folder");
        }
        let heights = vec![0_u8; 17 * 17 * 2];
        let file = folder.join(format!("height/L{level}/x{i}_z{j}.r16"));
        std::fs::write(file, heights).expect("the heights");
        let picture = image::RgbImage::from_pixel(17, 17, image::Rgb([128, 128, 128]));
        let file = folder.join(format!("colour/L{level}/x{i}_z{j}.png"));
        picture.save(file).expect("the colour");
    }
    folder.to_string_lossy().into_owned()
}

/// The header of two levels with tiles of 16 cells: the tiles `fine` under the tiles `wide`.
fn header_of(fine: &str, wide: &str) -> String {
    format!(
        r#"{{ "version": 1, "origin": [0, 0], "height_min": 0.0, "height_max": 65.535,
  "tile_cells": 16,
  "levels": [ {{ "spacing": 0.5, "tiles": [{fine}] }}, {{ "spacing": 2.0, "tiles": [{wide}] }} ] }}"#
    )
}

#[test]
fn req_phys_046_a_folder_that_nothing_can_be_made_of_makes_no_collider_and_no_panic() {
    // The two headers of the review of pull request 1730: no tile at all, and a tile so
    // far from the origin that its posts cannot be counted, with its maps as they should be.
    let empty = folder_of("no-tile", &header_of("", ""), &[]);
    let far = folder_of(
        "far-tile",
        &header_of("[134217728, 0]", "[33554432, 0]"),
        &[(0, 134_217_728, 0), (1, 33_554_432, 0)],
    );
    // Numbers that become no number, or an endless one, in 32 bits.
    let good = header_of("[0, 0]", "[0, 0]");
    let wide = good
        .replace(": 0.5,", ": 1e39,")
        .replace(": 2.0,", ": 4e39,");
    let tall = good
        .replace(": 0.0,", ": -3e38,")
        .replace(": 65.535", ": 3e38");
    let away = good.replace("[0, 0], \"height_min", "[1e39, 0], \"height_min");
    let odd = [("wide", wide), ("tall", tall), ("away", away)].map(|(name, header)| {
        assert_ne!(header, good, "{name}");
        folder_of(&format!("odd-{name}"), &header, &[(0, 0, 0), (1, 0, 0)])
    });
    for folder in [empty, far].into_iter().chain(odd) {
        let mut app = App::new();
        app.add_plugin(CorePlugin);
        app.add_plugin(PhysicsPlugin);
        app.add_plugin(TerrainPlugin);
        app.world_mut()
            .spawn((Transform::IDENTITY, Terrain::new(folder.clone())));
        steps(&mut app, 2);
        assert!(grounds(&mut app).is_empty(), "{folder}");
    }
}
