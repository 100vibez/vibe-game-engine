//! The pictures of blurred sprites: parts of a sheet, smaller versions, and tiles
//! (REQ-RND-100).

use super::sprites::square;
use super::stage::*;
use crate::common::*;
use crate::sprites::stage::picture;
use crate::texture_settings::{reader, File};
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{PictureRect, Smoothing, Sprite};
use vibe_engine::TileLayer;

const SIZE: (u32, u32) = (1920, 1080);

fn with_files(lens: &CameraLens, smoothing: Smoothing, files: &[File]) -> Option<HeadlessRenderer> {
    let scene = seen_through(dark(), lens);
    let mut renderer = open(&scene, &config(smoothing), SIZE)?;
    renderer.world_mut().insert_resource(reader(files));
    Some(renderer)
}

/// A square of `pixels` pixels of the screen at `distance`, with a part of the picture.
fn part_of(rect: PictureRect, pixels: f32, distance: f32) -> (Sprite, Transform) {
    let side = pixels * pixel_at(distance, SIZE.1);
    let sprite = Sprite {
        picture: Some("sheet.png".to_owned()),
        rect: Some(rect),
        pixels_per_unit: rect.width as f32 / side,
        ..square(side, 1.0)
    };
    let place = Transform::from_position(Vec3::new(0.0, 0.0, -distance));
    (sprite, place)
}

// REQ-RND-100, criterion 2
#[test]
fn req_rnd_100_a_blurred_part_of_a_sheet_shows_nothing_beside_it() {
    let cell = PictureRect::new(16, 32, 16, 16);
    let inside = |x: u32, y: u32| (16..32).contains(&x) && (32..48).contains(&y);
    // The light of the tests is green. The part has it all, or none of it.
    for (part, beside) in [(255, 0), (0, 255)] {
        let bytes = picture(64, 64, |x, y| {
            [0, if inside(x, y) { part } else { beside }, 0, 255]
        });
        let files = [("sheet.png", bytes)];
        for pixels in [3.0, 30.0, 200.0] {
            let lens = lens(1.5, 1.4);
            let mut renderer = require_gpu!(with_files(&lens, Smoothing::None, &files));
            renderer.world_mut().spawn(part_of(cell, pixels, 0.6));
            let light = light_of(&mut renderer, 3).sum() / (pixels * pixels);
            let wanted = f32::from(part) / 255.0;
            assert!(
                (light - wanted).abs() < 0.03,
                "{pixels} pixels: {light}, not {wanted}"
            );
        }
    }
}

// REQ-RND-100, criterion 2
#[test]
fn req_rnd_100_a_picture_does_not_jump_while_it_comes_nearer() {
    // Thin lines, whose smaller versions are darker, on a clear ground.
    let bytes = picture(64, 64, |x, y| {
        let is_line = x % 16 < 3 || y % 16 < 3;
        [255, 255, 255, if is_line { 255 } else { 0 }]
    });
    let lens = lens(1.5, 1.4);
    let files = [("sheet.png", bytes)];
    let mut renderer = require_gpu!(with_files(&lens, Smoothing::None, &files));
    let whole = PictureRect::new(0, 0, 64, 64);
    let entity = renderer.world_mut().spawn(part_of(whole, 40.0, 1.3));
    renderer.run(3).expect("frames are drawn");
    let (mut last, mut worst): (Option<Light>, f32) = (None, 0.0);
    // From a small blur to one larger than the sprite, past all numbers of samples.
    for step in 0..60 {
        let distance = 1.3 - 0.015 * step as f32;
        let world = renderer.world_mut();
        let mut place = world.get_mut::<Transform>(entity).expect("a sprite");
        place.position.z = -distance;
        let light = light_of(&mut renderer, 1);
        if let Some(last) = &last {
            let part = light.sum() / last.sum();
            // It is larger on the screen by the square of the distance.
            let larger = ((distance + 0.015) / distance).powi(2);
            worst = worst.max((part / larger - 1.0).abs());
        }
        last = Some(light);
    }
    assert!(worst < 0.04, "the light jumps by {worst} in a step");
}

// REQ-RND-100, criteria 1 and 2
#[test]
fn req_rnd_100_the_tiles_of_a_layer_are_blurred_too() {
    let files = crate::sprites::tiles::files("1 .\n. .");
    let side = 20.0 * pixel_at(0.6, SIZE.1);
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        let open_at = |lens: &CameraLens| {
            let mut renderer = with_files(lens, smoothing, &files)?;
            let layer = TileLayer::new("map.vtiles", "tiles.vsheet").with_tile_size(side, side);
            let corner = Vec3::new(-side / 2.0, side / 2.0, -0.6);
            let world = renderer.world_mut();
            world.spawn((layer, Transform::from_position(corner)));
            Some(light_of(&mut renderer, 24))
        };
        let focused = lens(0.6, 1.4);
        let sharp = require_gpu!(open_at(&focused));
        let away = lens(1.5, 1.4);
        let soft = open_at(&away).expect("a GPU");
        let part = soft.sum() / sharp.sum();
        assert!(
            (part - 1.0).abs() < 0.05,
            "{smoothing:?}: {part} of the light"
        );
        let middle = soft.around(SIZE.0 as usize / 2, SIZE.1 as usize / 2, 3);
        let found = soft.diameter(middle / 2.0);
        let wanted = expected_of_sprite(&away, 0.6) * SIZE.1 as f32;
        assert!(
            (found - wanted).abs() < 0.1 * wanted,
            "{smoothing:?}: {found}, not {wanted}"
        );
    }
}
