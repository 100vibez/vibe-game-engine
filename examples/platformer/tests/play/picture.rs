//! What the game shows, at the moments of a walk through the level. Each picture is drawn at
//! the size of the view, 480 × 270, and in a window of 1920 × 1080, where each of its pixels
//! is a square of 4 × 4.
//!
//! The pictures are written to `target/platformer/` for a look. Without a GPU the test is
//! skipped, unless `VIBE_REQUIRE_GPU` is set.

use image::{Rgba, RgbaImage};
use platformer::player::RUN_SPEED;
use platformer::{level, render_config, ASSETS, PIXELS_PER_UNIT, VIEW};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;

use crate::common::{camera, hold, loaded, put_player, seen};

/// The colour of the cap of the character, which nothing else has.
const CAP: Rgba<u8> = Rgba([177, 62, 83, 255]);

/// The colour of the shoes, the lowest pixels of the character.
const SHOES: Rgba<u8> = Rgba([93, 39, 93, 255]);

/// The colour of the top row of the grass, and of the bricks.
const GRASS: Rgba<u8> = Rgba([167, 240, 112, 255]);
const BRICKS: Rgba<u8> = Rgba([178, 206, 230, 255]);

/// The colour of the sky.
const SKY: Rgba<u8> = Rgba([0x73, 0xbe, 0xff, 255]);

/// A window of 1080p, which shows the view 4 times as large.
const WINDOW: (u32, u32) = (1920, 1080);

/// The camera at the lower left corner of the level.
const LEFT_CORNER: Vec2 = Vec2::new(15.0, 8.4375);

#[test]
fn the_pictures_of_a_walk_through_the_level() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    let Some(start) = draw(&mut app, "start") else {
        return;
    };
    assert_eq!(camera(&mut app), LEFT_CORNER);
    // Above the clouds and the platforms, at the right of the view.
    assert_eq!(*start.get_pixel(470, 2), SKY);
    expect_in_view(&mut app, &start);
    expect_standing_on(&start, GRASS);

    hold(&mut app, &["ArrowRight", "Space"], 20);
    let jumping = draw(&mut app, "mid-jump").expect("a GPU");
    expect_in_view(&mut app, &jumping);
    // More than a tile higher on the screen.
    let (in_the_air, _) = cap(&jumping).expect("the cap is seen");
    let (on_the_ground, _) = cap(&start).expect("the cap is seen");
    assert!(
        in_the_air[1] + 16 < on_the_ground[1],
        "{in_the_air:?} {on_the_ground:?}"
    );

    // The third platform, at a height of 10: the camera goes up with the character.
    put_player(&mut app, Vec2::new(18.5, 11.0));
    hold(&mut app, &[], 40);
    let high = draw(&mut app, "high-platform").expect("a GPU");
    assert!(camera(&mut app).y > LEFT_CORNER.y + 1.0);
    expect_in_view(&mut app, &high);
    expect_standing_on(&high, BRICKS);

    // Before the first gap the camera is over the character, which is in the middle.
    put_player(&mut app, Vec2::new(21.5, 4.5));
    hold(&mut app, &["ArrowRight"], 10);
    let gap = draw(&mut app, "gap").expect("a GPU");
    let (player, middle) = (seen(&mut app).place, camera(&mut app));
    // The camera is where the body is drawn, between the last two steps of the physics: up to
    // one step behind the body.
    let behind = player.x - middle.x;
    assert!(
        (0.0..=RUN_SPEED / 60.0 + 1e-3).contains(&behind),
        "{behind}"
    );
    expect_in_view(&mut app, &gap);

    // At the edges the camera stops, and the character is beside the middle.
    let right_corner = Vec2::new(level::SIZE.x - LEFT_CORNER.x, LEFT_CORNER.y);
    let edges = [
        ("left-edge", 1.5, LEFT_CORNER),
        ("right-edge", 84.5, right_corner),
        ("far-end", 93.5, right_corner),
    ];
    for (name, x, corner) in edges {
        put_player(&mut app, Vec2::new(x, 4.5));
        hold(&mut app, &[], 30);
        let picture = draw(&mut app, name).expect("a GPU");
        assert_eq!(camera(&mut app), corner, "{name}");
        expect_in_view(&mut app, &picture);
        expect_standing_on(&picture, GRASS);
    }
}

/// Checks that the character is seen where it is, at the place of the camera now.
fn expect_in_view(app: &mut App, picture: &RgbaImage) {
    expect_cap_over(picture, seen(app).place, camera(app));
}

/// Checks that the pixel under each of the lowest pixels of the shoes is the top row of a
/// tile of this colour: the character neither floats nor sinks.
fn expect_standing_on(picture: &RgbaImage, top: Rgba<u8>) {
    let (low, high) = cap(picture).expect("the cap is seen");
    let columns = low[0].saturating_sub(3)..=high[0] + 3;
    let shoes: Vec<(u32, u32)> = columns
        .flat_map(|x| (low[1]..VIEW.1).map(move |y| (x, y)))
        .filter(|&(x, y)| *picture.get_pixel(x, y) == SHOES)
        .collect();
    let lowest = shoes
        .iter()
        .map(|&(_, y)| y)
        .max()
        .expect("the shoes are seen");
    for (x, y) in shoes.into_iter().filter(|&(_, y)| y == lowest) {
        assert_eq!(
            *picture.get_pixel(x, y + 1),
            top,
            "under the shoe at {x}, {y}"
        );
    }
}

/// Checks that the cap is in the upper half of the cell of the character, whose middle is
/// at `player` in the world, seen by a camera at `camera`.
fn expect_cap_over(picture: &RgbaImage, player: Vec2, camera: Vec2) {
    let view = Vec2::new(VIEW.0 as f32, VIEW.1 as f32);
    let left_top = camera - Vec2::new(view.x, -view.y) / 2.0 / PIXELS_PER_UNIT;
    // The pixel of the view at the middle of the body; the cell has 9 rows above it.
    let middle = (player - left_top) * PIXELS_PER_UNIT * Vec2::new(1.0, -1.0);
    let (low, high) = cap(picture).expect("the cap is seen");
    let (cell_left, cell_top) = (middle.x - 8.0, middle.y - 9.0);
    let inside = |x: u32, y: u32| {
        let (x, y) = (x as f32 - cell_left, y as f32 - cell_top);
        (-1.0..17.0).contains(&x) && (-1.0..9.0).contains(&y)
    };
    let corners = [low, high];
    let fits = corners.iter().all(|[x, y]| inside(*x, *y));
    assert!(fits, "the cap at {low:?} to {high:?}, the body at {middle}");
}

/// The upper left and the lower right pixel of the cap.
fn cap(picture: &RgbaImage) -> Option<([u32; 2], [u32; 2])> {
    let mut found = picture.enumerate_pixels().filter(|(_, _, c)| **c == CAP);
    let (x, y, _) = found.next()?;
    let start = ([x, y], [x, y]);
    Some(found.fold(start, |(low, high), (x, y, _)| {
        (
            [low[0].min(x), low[1].min(y)],
            [high[0].max(x), high[1].max(y)],
        )
    }))
}

/// Draws what the game shows at the size of the view and in a window of [`WINDOW`], checks
/// that the window shows each pixel of the view as a square of 4 × 4, and writes both to
/// `target/platformer/`. Gives the picture of the view; `None` without a GPU.
fn draw(app: &mut App, name: &str) -> Option<RgbaImage> {
    let view = draw_at(app, VIEW)?;
    let window = draw_at(app, WINDOW).expect("a GPU");
    for (x, y, pixel) in window.enumerate_pixels() {
        assert_eq!(pixel, view.get_pixel(x / 4, y / 4), "{name}: {x}, {y}");
    }
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/platformer");
    std::fs::create_dir_all(folder).expect("a folder for the pictures");
    view.save(format!("{folder}/{name}.png"))
        .expect("the picture is written");
    let file = format!("{folder}/{name}-1080p.png");
    window.save(file).expect("the picture is written");
    Some(view)
}

/// Draws what the game shows in a window of this size.
fn draw_at(app: &mut App, (width, height): (u32, u32)) -> Option<RgbaImage> {
    let nothing = SceneDocument::new("platformer");
    let renderer = HeadlessRenderer::new(nothing, render_config(), width, height);
    let mut renderer = match renderer {
        Ok(renderer) => renderer,
        Err(err) if std::env::var_os("VIBE_REQUIRE_GPU").is_none() => {
            eprintln!("skipped, no GPU: {err}");
            return None;
        }
        Err(err) => panic!("no renderer: {err}"),
    };
    let world = renderer.world_mut();
    world.insert_resource(AssetRoot::new(ASSETS));
    copy_shown(app.world_mut(), world);
    Some(renderer.render(1).expect("a picture"))
}

/// Copies the camera, the layers of the tile map and the sprites into the world of the
/// renderer, which runs no systems of the game.
fn copy_shown(from: &mut World, to: &mut World) {
    let mut cameras = from.query::<(&Transform, &Camera, &PixelArtView)>();
    for (place, camera, view) in cameras.iter(from) {
        to.spawn((*place, camera.clone(), *view));
    }
    let mut layers = from.query::<(&Transform, &TileLayer)>();
    for (place, layer) in layers.iter(from) {
        to.spawn((*place, layer.clone()));
    }
    let mut sprites = from.query::<(&Transform, &Sprite)>();
    for (place, sprite) in sprites.iter(from) {
        to.spawn((*place, sprite.clone()));
    }
}
