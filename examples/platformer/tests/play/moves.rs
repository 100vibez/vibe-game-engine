//! The character falls, lands, runs and jumps, and the camera follows it.

use platformer::player::{self, RUN_SPEED};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_engine::TileColliders;
use vibe_physics_2d as physics;

use crate::common::{camera, hold, loaded, put_player, seen};

/// The height of the grass at the left of the level: rows 16 to 19 of the ground are solid.
const GRASS: f32 = 4.0;

/// The height of the top of the first platform of bricks, in row 14, columns 7 to 10.
const PLATFORM: f32 = 6.0;

/// The height of the top of the planks, in row 14, columns 49 to 51, between the crates and
/// the bricks; and a place on the grass under them.
const PLANKS: f32 = 6.0;
const UNDER_PLANKS: Vec2 = Vec2::new(50.5, 4.5);

/// The colliders of the ground: one for each line of the grid with a piece of the outline of
/// its tiles, and those pieces.
const COLLIDERS: usize = 42;
const PIECES: usize = 68;

#[test]
fn the_character_falls_and_lands_on_the_ground() {
    let mut app = loaded();
    let start = seen(&mut app);
    assert_eq!(start.place, player::START);
    assert_eq!(start.sprite.picture.as_deref(), Some("sprites/hero.png"));
    // In the air from the start: the last cell, of the list `fall`.
    assert_eq!(start.list, "fall");
    assert_eq!(start.sprite.rect, Some(PictureRect::new(48, 16, 16, 16)));

    hold(&mut app, &[], 10);
    let falling = seen(&mut app);
    assert!(falling.place.y < start.place.y - 0.1, "{falling:?}");
    assert!(!falling.stands);
    assert_eq!(falling.list, "fall");

    hold(&mut app, &[], 50);
    let landed = seen(&mut app);
    assert!((landed.feet() - GRASS).abs() < 0.02, "{landed:?}");
    assert!(
        (landed.place.x - player::START.x).abs() < 1e-4,
        "{landed:?}"
    );
    assert!(landed.stands);
    assert_eq!(landed.list, "idle");
}

#[test]
fn it_runs_and_jumps_onto_a_platform() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    let before = seen(&mut app);
    assert!(before.stands);

    // A jump to the right: up for 0.4 s, and down onto the platform after about 0.56 s.
    hold(&mut app, &["ArrowRight", "Space"], 15);
    let rising = seen(&mut app);
    assert_eq!(rising.list, "jump");
    assert!(!rising.sprite.mirror_x);
    assert!(rising.feet() > GRASS + 1.5, "{rising:?}");
    hold(&mut app, &["ArrowRight"], 15);
    assert_eq!(seen(&mut app).list, "fall");
    hold(&mut app, &["ArrowRight"], 15);
    let on_platform = seen(&mut app);
    assert!(
        (on_platform.feet() - PLATFORM).abs() < 0.02,
        "{on_platform:?}"
    );
    assert!(
        (7.0..11.0).contains(&on_platform.place.x),
        "{on_platform:?}"
    );
    assert!(on_platform.stands);
    assert_eq!(on_platform.list, "run");
    // 45 frames at full speed, and the first one before the body moves.
    let way = on_platform.place.x - before.place.x;
    assert!((way - RUN_SPEED * 44.0 / 60.0).abs() < 0.11, "{way}");

    // It stands where it stopped, and turns to the left with the key.
    hold(&mut app, &[], 10);
    let standing = seen(&mut app);
    assert!((standing.place.x - on_platform.place.x).abs() < 0.15);
    assert_eq!(standing.list, "idle");
    hold(&mut app, &["A"], 2);
    let turned = seen(&mut app);
    assert!(turned.sprite.mirror_x);
    assert_eq!(turned.list, "run");
    // The systems of the game have their order, also those of the physics in 2D against
    // those of the physics in 3D, which `Game` adds too.
    assert_eq!(app.unordered_systems(), []);
}

#[test]
fn it_cannot_jump_in_the_air() {
    let mut app = loaded();
    hold(&mut app, &["Space"], 10);
    let falling = seen(&mut app);
    assert!(!falling.stands);
    assert_eq!(falling.list, "fall");
}

#[test]
fn a_fall_into_the_pit_starts_again() {
    let mut app = loaded();
    // Over the first gap, in columns 23 to 25, with nothing under it.
    put_player(&mut app, Vec2::new(24.5, 5.0));
    hold(&mut app, &[], 40);
    assert!(seen(&mut app).place.y < 0.0);
    hold(&mut app, &[], 25);
    let again = seen(&mut app);
    assert_eq!(again.place.x, player::START.x);
    assert!(again.place.y > GRASS, "{again:?}");
}

/// The pieces of each collider that the engine made for the layer `name`, and whether each
/// collider is one-way.
fn colliders_of(app: &mut App, name: &str) -> Vec<(Vec<[Vec2; 2]>, bool)> {
    let world = app.world_mut();
    let mut layers = world.query_filtered::<(Entity, &Name), With<TileColliders>>();
    let layer = layers.iter(world).find(|(_, layer)| layer.as_str() == name);
    let (layer, _) = layer.expect("the layer has `TileColliders`");
    let mut colliders = world.query::<(&Parent, &physics::Collider, Option<&physics::OneWay>)>();
    colliders
        .iter(world)
        .filter(|(parent, _, _)| parent.get() == layer)
        .map(|(_, collider, one_way)| match &collider.shape {
            physics::ColliderShape::Segments { segments } => (segments.clone(), one_way.is_some()),
            other => panic!("a collider of {name} has segments, not {other:?}"),
        })
        .collect()
}

#[test]
fn the_ground_has_the_colliders_that_the_engine_makes_from_its_tiles() {
    let mut app = loaded();
    let world = app.world_mut();
    // The layers of the scene file that have `TileColliders`, and no other.
    let mut layers = world.query_filtered::<&Name, With<TileColliders>>();
    let mut names: Vec<&str> = layers.iter(world).map(Name::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["Ground", "Planks"]);
    let ground = colliders_of(&mut app, "Ground");
    assert!(ground.iter().all(|(_, one_way)| !one_way));
    let segments: Vec<Vec<[Vec2; 2]>> = ground.into_iter().map(|(pieces, _)| pieces).collect();
    // The outline of the 444 solid tiles: one collider for each line of the grid that has a
    // piece of it, and a piece for each straight stretch of it.
    assert_eq!(segments.len(), COLLIDERS);
    assert_eq!(segments.iter().map(Vec::len).sum::<usize>(), PIECES);
    // The top of the first platform, in the plane of the layer, whose corner is at 0, 20.
    let platform = [Vec2::new(7.0, -14.0), Vec2::new(11.0, -14.0)];
    assert!(segments.iter().flatten().any(|piece| *piece == platform));

    // The planks: their upper edge only, one piece, solid from above.
    let top = vec![[Vec2::new(49.0, -14.0), Vec2::new(52.0, -14.0)]];
    assert_eq!(colliders_of(&mut app, "Planks"), [(top, true)]);
}

#[test]
fn it_jumps_up_through_the_planks_and_lands_on_them() {
    let mut app = loaded();
    put_player(&mut app, UNDER_PLANKS);
    hold(&mut app, &[], 20);
    let under = seen(&mut app);
    assert!((under.feet() - GRASS).abs() < 0.02, "{under:?}");
    assert!(under.stands);

    // Straight up: the head goes through the planks, and the feet rise 2.4 over the grass.
    hold(&mut app, &["Space"], 20);
    let through = seen(&mut app);
    assert!(through.feet() > PLANKS, "{through:?}");
    assert_eq!(through.list, "jump");
    hold(&mut app, &[], 40);
    let on_planks = seen(&mut app);
    assert!((on_planks.feet() - PLANKS).abs() < 0.02, "{on_planks:?}");
    assert!((on_planks.place.x - UNDER_PLANKS.x).abs() < 1e-4);
    assert!(on_planks.stands);
    assert_eq!(on_planks.list, "idle");
}

#[test]
fn down_and_jump_drop_through_the_planks_and_jump_elsewhere() {
    let mut app = loaded();
    put_player(&mut app, Vec2::new(UNDER_PLANKS.x, PLANKS + 0.5));
    hold(&mut app, &[], 20);
    assert!((seen(&mut app).feet() - PLANKS).abs() < 0.02);

    // Down alone does nothing.
    hold(&mut app, &["ArrowDown"], 10);
    let still = seen(&mut app);
    assert!(
        (still.feet() - PLANKS).abs() < 0.02 && still.stands,
        "{still:?}"
    );

    // Down with the jump: through the planks, onto the grass under them.
    hold(&mut app, &["ArrowDown", "Space"], 8);
    let dropping = seen(&mut app);
    assert!(dropping.feet() < PLANKS - 0.1, "{dropping:?}");
    assert!(!dropping.stands);
    assert_eq!(dropping.list, "fall");
    hold(&mut app, &[], 30);
    let below = seen(&mut app);
    assert!(
        (below.feet() - GRASS).abs() < 0.02 && below.stands,
        "{below:?}"
    );

    // On the grass, which is solid, the same keys jump.
    hold(&mut app, &["S", "Space"], 10);
    let jumping = seen(&mut app);
    assert!(jumping.feet() > GRASS + 1.0, "{jumping:?}");
    assert_eq!(jumping.list, "jump");
}

#[test]
fn the_view_is_480_by_270_pixels_in_every_window() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    for (width, height) in [(1000, 700), (333, 999), (2561, 1080), (200, 100)] {
        app.world_mut()
            .insert_resource(ScreenSize { width, height });
        hold(&mut app, &[], 2);
        // The camera stops where the view of 30 by 16.875 units meets the lower left corner.
        let corner = camera(&mut app) - Vec2::new(15.0, 8.4375);
        assert!(corner.length() < 1e-4, "{width} x {height}: {corner}");
    }
    // And over the character, where no edge is near.
    put_player(&mut app, Vec2::new(45.5, 4.5));
    hold(&mut app, &[], 1);
    let player = seen(&mut app).place;
    assert!((camera(&mut app).x - player.x).abs() < 1e-4);
}

#[test]
fn it_walks_along_the_grass_and_jumps_up_the_crates_onto_the_hill() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    let start = seen(&mut app);
    // Over the seams of the tiles at full speed, at one height within a 60th of a pixel.
    for _ in 0..120 {
        hold(&mut app, &["ArrowRight"], 1);
        let walking = seen(&mut app);
        assert!((walking.feet() - start.feet()).abs() < 1e-3, "{walking:?}");
        assert!(walking.stands, "{walking:?}");
    }
    let walked = seen(&mut app).place.x - start.place.x;
    assert!((walked - RUN_SPEED * 2.0).abs() < 0.11, "{walked}");

    // Before the first crate, then right with a jump whenever it stands, up the stairs of
    // crates a tile high each, onto the hill, whose top is at a height of 8.
    put_player(&mut app, Vec2::new(26.5, 4.5));
    hold(&mut app, &[], 20);
    for _ in 0..180 {
        let now = seen(&mut app);
        if now.place.x > 33.5 {
            break;
        }
        let keys: &[&str] = if now.stands {
            &["ArrowRight", "Space"]
        } else {
            &["ArrowRight"]
        };
        hold(&mut app, keys, 1);
    }
    // The last jump may have started on the hill.
    hold(&mut app, &[], 60);
    let on_hill = seen(&mut app);
    assert!((on_hill.feet() - 8.0).abs() < 0.02, "{on_hill:?}");
    assert!((32.0..37.0).contains(&on_hill.place.x), "{on_hill:?}");
    assert!(on_hill.stands);
}
