//! What the game shows, at the moments of a walk through the level. Each picture is drawn at
//! the size of the view, 480 × 270, and in a window of 1920 × 1080, where each of its pixels
//! is a square of 4 × 4.
//!
//! The pictures are written to `target/platformer/` for a look. Without a GPU the test is
//! skipped, unless `VIBE_REQUIRE_GPU` is set.

use std::sync::{Mutex, OnceLock};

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

/// The colour of the top row of the planks.
const PLANKS: Rgba<u8> = Rgba([236, 186, 120, 255]);

/// The colour of the upper part of a cloud.
const CLOUD: Rgba<u8> = Rgba([244, 244, 244, 255]);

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
    // The middle of the cloud in row 4, where the file puts it.
    expect_cloud(&start, LEFT_CORNER, [5, 4]);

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

    // On the planks between the crates and the bricks, which it jumped up through.
    put_player(&mut app, Vec2::new(50.5, 4.5));
    hold(&mut app, &[], 20);
    hold(&mut app, &["Space"], 20);
    hold(&mut app, &[], 30);
    let planks = draw(&mut app, "planks").expect("a GPU");
    expect_in_view(&mut app, &planks);
    expect_standing_on(&planks, PLANKS);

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

    draw_the_edges(&mut app);
}

/// At the edges the camera stops, and the character is beside the middle. At the right edge
/// the camera went 66 tiles to the right, and the clouds half as far: the cloud in row 5, 43
/// tiles to the right of the one in row 4, is in view.
fn draw_the_edges(app: &mut App) {
    let right_corner = Vec2::new(level::SIZE.x - LEFT_CORNER.x, LEFT_CORNER.y);
    let edges = [
        ("left-edge", 1.5, LEFT_CORNER, [5, 4]),
        ("right-edge", 84.5, right_corner, [48, 5]),
        ("far-end", 93.5, right_corner, [48, 5]),
    ];
    for (name, x, corner, cloud) in edges {
        put_player(app, Vec2::new(x, 4.5));
        hold(app, &[], 30);
        let picture = draw(app, name).expect("a GPU");
        assert_eq!(camera(app), corner, "{name}");
        expect_in_view(app, &picture);
        expect_standing_on(&picture, GRASS);
        expect_cloud(&picture, corner, cloud);
    }
}

/// Checks that the clouds are drawn as they follow a camera at `camera`: the pixel in row 10
/// and column 8 of the tile in `column` and `row` of their file has the colour of a cloud.
fn expect_cloud(picture: &RgbaImage, camera: Vec2, [column, row]: [i64; 2]) {
    // In pixels of the pictures. The camera and the move of the clouds are whole pixels, halves
    // go up; the layer is a whole number of pixels to the left and down from its corner.
    let whole = |value: f32| (value * PIXELS_PER_UNIT + 0.5).floor() as i64;
    let camera = [whole(camera.x), whole(camera.y)];
    let moved = camera.map(|place| ((1.0 - level::CLOUDS) * place as f32 + 0.5).floor() as i64);
    let start = [VIEW.0 / 2, VIEW.1 / 2].map(i64::from);
    let back = start.map(|place| ((1.0 - level::CLOUDS) * place as f32).round() as i64);
    let corner = [-back[0], whole(level::SIZE.y) - back[1]];
    let left = corner[0] + moved[0] + column * 16 + 8;
    let top = corner[1] + moved[1] - row * 16 - 10;
    let x = left - (camera[0] - start[0]);
    let y = (camera[1] + start[1]) - top;
    let pixel = picture.get_pixel(x as u32, y as u32);
    assert_eq!(*pixel, CLOUD, "the cloud at ({x}, {y}) of the view");
}

/// Where the pictures are written.
pub fn folder() -> std::path::PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/platformer").into()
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
    let folder = folder();
    std::fs::create_dir_all(&folder).expect("a folder for the pictures");
    view.save(folder.join(format!("{name}.png")))
        .expect("the picture is written");
    let file = folder.join(format!("{name}-1080p.png"));
    window.save(file).expect("the picture is written");
    Some(view)
}

/// Draws what the game shows in a window of this size.
fn draw_at(app: &mut App, size: (u32, u32)) -> Option<RgbaImage> {
    let mut renderer = renderer_with(app, size)?;
    Some(renderer.render(1).expect("a picture"))
}

/// Keeps the GPU driver loaded until this test program ends. Every test calls it before it
/// opens the GPU.
///
/// The Vulkan loader loads the driver with the first instance and unloads it with the last.
/// `cargo test` runs the tests in threads of one process, and that process could crash when
/// two tests opened their instances at the same time (#523, #1003). While one renderer stays
/// open, the driver stays loaded; the first call makes it while the others wait.
fn keep_driver_loaded() {
    static DRIVER: OnceLock<Mutex<Option<HeadlessRenderer>>> = OnceLock::new();
    DRIVER.get_or_init(|| {
        let nothing = SceneDocument::new("driver");
        Mutex::new(HeadlessRenderer::new(nothing, render_config(), 1, 1).ok())
    });
}

/// A renderer of a window of this size, with what the game shows; `None` without a GPU.
pub fn renderer_with(app: &mut App, (width, height): (u32, u32)) -> Option<HeadlessRenderer> {
    keep_driver_loaded();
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
    Some(renderer)
}

/// Copies the camera, the layers of the tile map with how they follow the camera, and the
/// sprites into the world of the renderer, which runs no systems of the game.
fn copy_shown(from: &mut World, to: &mut World) {
    let mut cameras = from.query::<(&Transform, &Camera, &PixelArtView)>();
    for (place, camera, view) in cameras.iter(from) {
        to.spawn((*place, camera.clone(), *view));
    }
    let mut layers = from.query::<(&Transform, &TileLayer, Option<&Parallax>)>();
    for (place, layer, far) in layers.iter(from) {
        let layer = to.spawn((*place, layer.clone()));
        if let Some(far) = far {
            to.insert(layer, *far);
        }
    }
    let mut sprites = from.query::<(&Transform, &Sprite)>();
    for (place, sprite) in sprites.iter(from) {
        to.spawn((*place, sprite.clone()));
    }
}
