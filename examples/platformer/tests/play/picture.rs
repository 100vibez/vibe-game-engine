//! What the game shows: the pictures of a run and a jump, drawn at the size of the view.
//!
//! The pictures are written to `target/platformer/` for a look. Without a GPU the test is
//! skipped, unless `VIBE_REQUIRE_GPU` is set.

use image::{Rgba, RgbaImage};
use platformer::player::RUN_SPEED;
use platformer::{render_config, ASSETS, PIXELS_PER_UNIT, VIEW};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;

use crate::common::{camera, hold, loaded, put_player, seen};

/// The colour of the cap of the character, which nothing else has.
const CAP: Rgba<u8> = Rgba([177, 62, 83, 255]);

/// The colour of the sky.
const SKY: Rgba<u8> = Rgba([0x73, 0xbe, 0xff, 255]);

#[test]
fn the_pictures_of_a_run_and_a_jump() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    let Some(standing) = draw(&mut app, "standing") else {
        return;
    };
    assert_eq!(standing.dimensions(), VIEW);
    // Above the clouds and the platforms, at the right of the view.
    assert_eq!(*standing.get_pixel(300, 2), SKY);
    expect_cap_over(&standing, seen(&mut app).place, camera(&mut app));

    hold(&mut app, &["ArrowRight", "Space"], 20);
    let jumping = draw(&mut app, "jumping").expect("a GPU");
    expect_cap_over(&jumping, seen(&mut app).place, camera(&mut app));
    // More than a tile higher on the screen.
    let (in_the_air, _) = cap(&jumping).expect("the cap is seen");
    let (on_the_ground, _) = cap(&standing).expect("the cap is seen");
    assert!(
        in_the_air[1] + 16 < on_the_ground[1],
        "{in_the_air:?} {on_the_ground:?}"
    );

    hold(&mut app, &["ArrowRight"], 25);
    draw(&mut app, "on the platform").expect("a GPU");

    // Further to the right the camera is over the character, which is then in the middle.
    put_player(&mut app, Vec2::new(18.5, 3.5));
    hold(&mut app, &["ArrowRight"], 10);
    let middle = draw(&mut app, "at the gap").expect("a GPU");
    let (player, camera) = (seen(&mut app).place, camera(&mut app));
    // The camera is where the body is drawn, between the last two steps of the physics: up to
    // one step behind the body.
    let behind = player.x - camera.x;
    assert!(
        (0.0..=RUN_SPEED / 60.0 + 1e-3).contains(&behind),
        "{behind}"
    );
    expect_cap_over(&middle, player, camera);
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

/// Draws what the game shows, in a window of the size of the view, and writes it to
/// `target/platformer/`. `None` without a GPU.
fn draw(app: &mut App, name: &str) -> Option<RgbaImage> {
    let nothing = SceneDocument::new("platformer");
    let renderer = HeadlessRenderer::new(nothing, render_config(), VIEW.0, VIEW.1);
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
    let picture = renderer.render(1).expect("a picture");

    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/platformer");
    std::fs::create_dir_all(folder).expect("a folder for the pictures");
    let file = format!("{folder}/{}.png", name.replace(' ', "-"));
    picture.save(&file).expect("the picture is written");
    Some(picture)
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
