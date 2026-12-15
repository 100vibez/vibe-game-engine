//! Sprites and tile layers that follow the camera by a part (REQ-RND-070).

use image::Rgba32FImage;

use super::stage::*;
use super::tiles::{files, layer, PICTURE};
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Camera, Mesh, PictureRect, RenderConfig, Smoothing, Sprite};
use vibe_engine::{Parallax, TileLayer};

/// Moves the camera of a stage to `[x, y]`, at its distance.
pub fn look_from(stage: &mut Stage, view: View, [x, y]: [f32; 2]) {
    let world = stage.renderer.world_mut();
    let mut cameras = world.query::<(&mut Transform, &Camera)>();
    for (mut place, _) in cameras.iter_mut(world) {
        place.position = view.eye() + Vec3::new(x, y, 0.0);
    }
}

/// A green sprite of 8 x 8 units, from the cells of the tiles.
fn green() -> Sprite {
    let part = PictureRect::new(8, 0, 8, 8);
    Sprite::new(PICTURE[0])
        .with_rect(part)
        .with_pixels_per_unit(1.0)
}

/// Puts a tile layer of 2 x 2 tiles of 8 units, red, green, blue and none, with its corner at
/// (-8, 8), and a green sprite at (20, 0), both under one entity with `factor`.
fn layers(stage: &mut Stage, factor: [f32; 2]) -> Entity {
    let world = stage.renderer.world_mut();
    let root = world.spawn((Transform::default(), Parallax::new(factor)));
    let tiles = world.spawn((layer(8.0), at(-8.0, 8.0, 0.0)));
    let sprite = world.spawn((green(), at(20.0, 0.0, 0.0)));
    for child in [tiles, sprite] {
        world.set_parent(child, root).expect("a parent");
    }
    root
}

// REQ-RND-070, criteria 1, 2 and 3
#[test]
fn req_rnd_070_a_layer_is_drawn_where_the_camera_sees_it() {
    for view in VIEWS {
        let mut stage = require_gpu!(Stage::new(view, &files("0 1\n2 .")));
        let root = layers(&mut stage, [0.5, 0.25]);
        let first = stage.shoot();
        assert_eq!(first.extent(), Some([-8.0, 8.0, 24.0, -8.0]), "{view:?}");
        // The camera goes 16 to the right and 8 up: the layer goes half of that and a quarter
        // of that with it, and on the screen the rest the other way.
        look_from(&mut stage, view, [16.0, 8.0]);
        let moved = stage.shoot();
        let what = format!("{view:?}, the camera moved");
        assert_eq!(moved.extent(), Some([-16.0, 6.0, 16.0, -10.0]), "{what}");
        moved.shows([-12.0, 2.0], RED, &what);
        moved.shows([-4.0, 2.0], GREEN, &what);
        moved.shows([-12.0, -6.0], BLUE, &what);
        moved.shows([12.0, -2.0], GREEN, "the sprite");

        // At 0 the layer is fixed to the screen: the same picture as before.
        let world = stage.renderer.world_mut();
        world.insert(root, Parallax::new([0.0, 0.0]));
        assert!(stage.shoot() == first, "{view:?}: fixed to the screen");
        // At 1 it is in the world, as without the component.
        let world = stage.renderer.world_mut();
        world.insert(root, Parallax::new([1.0, 1.0]));
        let in_world = stage.shoot();
        let world = stage.renderer.world_mut();
        world.remove::<Parallax>(root);
        assert!(stage.shoot() == in_world, "{view:?}: in the world");
        assert_eq!(in_world.extent(), Some([-24.0, 0.0, 8.0, -16.0]));
    }
}

fn draw_calls(renderer: &mut HeadlessRenderer) -> u64 {
    renderer.run(1).expect("a frame should render");
    renderer.frame_counts().draw_calls
}

// REQ-RND-070, criterion 5
#[test]
fn req_rnd_070_the_blocks_seen_are_those_where_the_layer_is_drawn() {
    // 48 x 32 tiles of 4 units: 3 x 2 blocks of 64 units, around the middle of the world.
    let row = vec!["0"; 48].join(" ");
    let map = vec![row; 32].join("\n");
    let mut stage = require_gpu!(Stage::new(View::Flat, &files(&map)));
    stage.renderer.run(3).expect("frames should render");
    let without = draw_calls(&mut stage.renderer);
    let world = stage.renderer.world_mut();
    let tiles = world.spawn((layer(4.0), at(-96.0, 64.0, 0.0)));
    let first = stage.shoot();
    assert_eq!(draw_calls(&mut stage.renderer), without + 6);
    // The camera is 300 to the right. Where the layer is in the world, the camera sees only
    // the blocks of its last column. Fixed to the screen, it is all in view.
    look_from(&mut stage, View::Flat, [300.0, 0.0]);
    assert_eq!(draw_calls(&mut stage.renderer), without + 2);
    let world = stage.renderer.world_mut();
    world.insert(tiles, Parallax::new([0.0, 0.0]));
    assert_eq!(draw_calls(&mut stage.renderer), without + 6);
    assert!(stage.shoot() == first, "fixed to the screen");
    // At 2, it is 300 to the left of where it is in the world: out of view.
    let world = stage.renderer.world_mut();
    world.insert(tiles, Parallax::new([2.0, 1.0]));
    assert_eq!(draw_calls(&mut stage.renderer), without);
}

/// A black wall far behind, as in the tests of motion.
fn wall(stage: &mut Stage) {
    let wall = Transform {
        position: Vec3::new(0.0, 0.0, -20.0),
        scale: Vec3::new(9000.0, 900.0, 2.0),
        ..Default::default()
    };
    let world = stage.renderer.world_mut();
    world.spawn((wall, Mesh::cube(), matte(0.0, 0.0, 0.0)));
}

/// A tile layer of thin lines, 2 x 2 tiles of 33 units, fixed to the screen.
fn lines(config: &RenderConfig, view: View) -> Option<(Stage, Entity)> {
    let lines = picture(33, 33, |x, y| {
        let is_line = x % 8 == 0 || y % 8 == 0;
        [255, 255, 255, if is_line { 255 } else { 0 }]
    });
    let sheet = "picture = 'lines.png'\n[grid]\ncell = [33, 33]\ncolumns = 1\nrows = 1\n";
    let files = [
        ("lines.png", lines),
        ("lines.vsheet", sheet.as_bytes().to_vec()),
        ("lines.vtiles", b"tiles = '''\n0 0\n0 0\n'''\n".to_vec()),
    ];
    let mut stage = Stage::with(view, &files, config)?;
    wall(&mut stage);
    let layer = TileLayer::new("lines.vtiles", "lines.vsheet").with_tile_size(33.0, 33.0);
    let fixed = (layer, at(-33.0, 33.0, 0.0), Parallax::new([0.0, 0.0]));
    let layer = stage.renderer.world_mut().spawn(fixed);
    Some((stage, layer))
}

/// How much light of the layer is where it is not, and how much is lost where it is, in the
/// last of some frames in which the camera moves, as parts of the light of a still camera.
fn trail(view: View) -> Option<(f32, f32)> {
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..plain()
    };
    let (mut stage, layer) = lines(&config, view)?;
    stage.renderer.run(16).expect("frames should render");
    let mut moving = None;
    for frame in 1..=20 {
        look_from(&mut stage, view, [frame as f32 * 2.3, frame as f32 * -1.1]);
        moving = Some(light_of(&mut stage));
    }
    let moving = moving?;
    stage.renderer.run(32).expect("frames should render");
    let still = light_of(&mut stage);
    assert!(stage.renderer.world_mut().despawn(layer));
    stage.renderer.run(16).expect("frames should render");
    let wall = light_of(&mut stage);
    let (mut behind, mut lost, mut all) = (0.0, 0.0, 0.0);
    let seen =
        |picture: &Rgba32FImage, x, y| picture.get_pixel(x, y).0[1] - wall.get_pixel(x, y).0[1];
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

fn light_of(stage: &mut Stage) -> Rgba32FImage {
    stage.renderer.render_hdr(1).expect("a frame should render")
}

// REQ-RND-070, criterion 7
#[test]
fn req_rnd_070_a_layer_fixed_to_the_screen_leaves_no_trail() {
    for view in VIEWS {
        let (behind, lost) = require_gpu!(trail(view));
        println!("{view:?}: {behind} behind, {lost} lost");
        assert!(behind < 0.01, "{view:?}: {behind} is behind");
        // Measured: 0.01, and 0.51 when a block does not know where it was drawn before.
        assert!(lost < 0.05, "{view:?}: {lost} is lost");
    }
}
