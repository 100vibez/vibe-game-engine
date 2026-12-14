//! A sheet and its picture in memory, and an app whose frames are as long as a test says.
//! Each test program uses a part of it.
#![allow(dead_code)]

use std::time::Duration;

use vibe_engine::core::Clock;
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;

use crate::asset_files::{settle, Files};

pub const HERO: &str = "sprites/hero.vsheet";
pub const PICTURE: &str = "sprites/hero.png";

/// Eight cells and a rectangle beside them, in a picture of 96x48 pixels.
pub const TEXT: &str = r#"
picture = "sprites/hero.png"

[grid]
cell = [16, 24]
columns = 4
rows = 2

[rects]
sword = [64, 0, 32, 16]

[lists.walk]
time = 0.1
frames = [4, 5, 6, 7]

[lists.attack]
time = 0.05
frames = [0, { cell = 1, time = 0.2 }, "sword"]

[lists.same]
time = 0.1
frames = [2, 2, 2, 3]
"#;

/// The cell of the grid of [`TEXT`].
pub fn cell(index: u32) -> PictureRect {
    PictureRect::new(index % 4 * 16, index / 4 * 24, 16, 24)
}

/// The content of a picture file of this size.
pub fn png_of(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    let picture = image::RgbaImage::new(width, height);
    let written = picture.write_to(&mut bytes, image::ImageFormat::Png);
    written.expect("a PNG in memory");
    bytes.into_inner()
}

/// The files of the tests of the assets, with the sheet and its picture.
pub fn sheet_files() -> Files {
    let files = Files::good();
    files.write(HERO, TEXT.as_bytes().to_vec());
    files.write(PICTURE, png_of(96, 48));
    files
}

/// An app whose frames have no length, until [`pass`] gives one a length.
pub fn still_app(files: &Files) -> App {
    Game::new()
        .resource(files.reader())
        .resource(Clock::with_frames_of(Duration::ZERO))
        .into_app()
}

/// Runs one frame that is this long.
pub fn pass(app: &mut App, length: Duration) {
    let mut clock = app.world_mut().resource_mut::<Clock>();
    clock.set_max_frame(Duration::MAX);
    clock.set_frame(length);
    app.update();
    let mut clock = app.world_mut().resource_mut::<Clock>();
    clock.set_frame(Duration::ZERO);
}

pub fn millis(app: &mut App, length: u64) {
    pass(app, Duration::from_millis(length));
}

/// An app with one sprite that plays, whose sheet is loaded and which shows its first frame.
pub fn playing(animation: SpriteAnimation) -> (App, Entity) {
    let mut app = still_app(&sheet_files());
    let entity = app.world_mut().spawn((Sprite::default(), animation));
    settle(&mut app);
    app.update();
    (app, entity)
}

pub fn sprite(app: &App, entity: Entity) -> &Sprite {
    app.world().get::<Sprite>(entity).expect("the sprite")
}

pub fn animation(app: &App, entity: Entity) -> &SpriteAnimation {
    let found = app.world().get::<SpriteAnimation>(entity);
    found.expect("what the sprite plays")
}

/// Changes what a sprite plays, as a system of the game does.
pub fn change(app: &mut App, entity: Entity, change: impl FnOnce(&mut SpriteAnimation)) {
    let found = app.world_mut().get_mut::<SpriteAnimation>(entity);
    change(&mut found.expect("what the sprite plays"));
}
