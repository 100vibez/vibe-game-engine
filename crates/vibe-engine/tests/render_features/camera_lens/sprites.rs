//! Sprites have a blur of their own (REQ-RND-100).

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Smoothing, Sprite, SpriteFacing, TextInWorld, TextLight};
use vibe_engine::scene::SceneBuilderExt;

const SIZE: (u32, u32) = (1920, 1080);

/// A white square of `side` metres that faces the camera, with `strength` times the light of
/// white.
pub fn square(side: f32, strength: f32) -> Sprite {
    Sprite {
        color: Vec3::splat(strength).extend(1.0).into(),
        pixels_per_unit: 1.0 / side,
        facing: SpriteFacing::Camera,
        ..Sprite::default()
    }
}

fn add(scene: &mut TestScene, sprite: &Sprite, place: Vec3) {
    let entity = scene.doc.spawn("Sprite").position_vec(place);
    entity.component("Sprite", sprite).build();
}

fn seen(scene: TestScene, lens: Option<&CameraLens>, smoothing: Smoothing) -> Option<Light> {
    let scene = match lens {
        Some(lens) => seen_through(scene, lens),
        None => scene,
    };
    let mut renderer = open(&scene, &config(smoothing), SIZE)?;
    let frames = if smoothing == Smoothing::Temporal {
        32
    } else {
        2
    };
    Some(light_of(&mut renderer, frames))
}

// REQ-RND-100, criteria 1 and 2
#[test]
fn req_rnd_100_a_sprite_has_the_blur_of_its_distance_and_keeps_its_light() {
    let lens = lens(1.5, 1.4);
    // Before the focus and behind it, much smaller than its blur, as large, and larger.
    for (distance, pixels) in [
        (0.6, 4.0),
        (0.6, 40.0),
        (0.6, 150.0),
        (20.0, 3.0),
        (20.0, 60.0),
    ] {
        for smoothing in [Smoothing::None, Smoothing::Temporal] {
            let scene = || {
                let mut scene = dark();
                let side = pixels * pixel_at(distance, SIZE.1);
                add(
                    &mut scene,
                    &square(side, 10.0),
                    Vec3::new(0.0, 0.0, -distance),
                );
                scene
            };
            // Temporal smoothing takes light from a small and sharp bright square itself.
            let sharp = require_gpu!(seen(scene(), None, Smoothing::None));
            let soft = seen(scene(), Some(&lens), smoothing).expect("a GPU");
            let part = soft.sum() / sharp.sum();
            let what = format!("{pixels} pixels at {distance} m, {smoothing:?}");
            assert!((part - 1.0).abs() < 0.05, "{what}: {part} of the light");

            // The width of a square that a disc has spread, at half of its light: that of the
            // disc or that of the square, whichever is larger.
            let disc = expected_of_sprite(&lens, distance) * SIZE.1 as f32;
            let middle = soft.around(SIZE.0 as usize / 2, SIZE.1 as usize / 2, 3);
            let found = soft.diameter(middle / 2.0);
            let square = 2.0 * pixels / std::f32::consts::PI.sqrt();
            if disc > 3.0 * pixels || pixels > 2.0 * disc {
                let wanted = disc.max(square);
                let off = (found - wanted).abs();
                assert!(
                    off < (0.06 * wanted).max(1.5),
                    "{what}: {found}, not {wanted}"
                );
            }
        }
    }
}

// REQ-RND-100, criterion 1
#[test]
fn req_rnd_100_a_sprite_at_the_focus_is_as_sharp_as_without_a_lens() {
    let scene = || {
        let mut scene = dark();
        add(&mut scene, &square(0.3, 1.0), Vec3::new(0.1, 0.05, -1.5));
        scene
    };
    let sharp = require_gpu!(seen(scene(), None, Smoothing::None));
    let soft = seen(scene(), Some(&lens(1.5, 1.4)), Smoothing::None).expect("a GPU");
    assert!(sharp.sum() > 1000.0, "the sprite is seen");
    assert!(soft.apart(&sharp) < 0.01, "{}", soft.apart(&sharp));
}

// REQ-RND-100, criterion 3
#[test]
fn req_rnd_100_a_soft_sprite_leaves_the_sharp_wall_behind_it_alone() {
    let scene = |sprite: bool| {
        let mut scene = dark();
        for bar in -20..20 {
            let pixel = pixel_at(1.5, SIZE.1);
            let place = Vec3::new(bar as f32 * 12.0 * pixel, 0.0, -1.5);
            let size = Vec3::new(4.0 * pixel, 400.0 * pixel, 0.001);
            scene.cube(place, size, glowing(Vec3::ONE, 1.0));
        }
        if sprite {
            let near = Vec3::new(0.0, 0.0, -0.4);
            add(&mut scene, &square(6.0 * pixel_at(0.4, SIZE.1), 1.0), near);
        }
        scene
    };
    let lens = lens(1.5, 1.4);
    let wall = require_gpu!(seen(scene(false), Some(&lens), Smoothing::None));
    let both = seen(scene(true), Some(&lens), Smoothing::None).expect("a GPU");
    // A veil: it takes and adds a small part of the light, and no edge of the wall gets softer.
    let steps = |light: &Light| {
        let row = (760..1160).map(|x| (light.at(x + 1, 540) - light.at(x, 540)).powi(2));
        row.sum::<f32>()
    };
    let part = steps(&both) / steps(&wall);
    assert!((0.95..=1.01).contains(&part), "{part} of the edges");
    assert!(both.apart(&wall) > 0.002, "the sprite is there");
}

// REQ-RND-100, criterion 5
#[test]
fn req_rnd_100_texts_stay_over_the_sprites_that_they_were_over() {
    // The light of a text before or behind a sprite, or in front of everything.
    let scene = |text_at: f32, hidden_by_objects: bool| {
        let mut scene = dark();
        let mut text = TextInWorld::new("HHHH");
        text.look.size = 0.1 * text_at;
        text.light = TextLight::Own(1.0);
        text.look.color = [0.0, 1.0, 0.0, 1.0].into();
        text.hidden_by_objects = hidden_by_objects;
        let entity = scene.doc.spawn("Text");
        let entity = entity.position_vec(Vec3::new(0.0, 0.0, -text_at));
        entity.component("TextInWorld", &text).build();
        let mut black = square(3.0, 0.0);
        black.color = [0.0, 0.0, 0.0, 1.0].into();
        add(&mut scene, &black, Vec3::new(0.0, 0.0, -1.2));
        scene
    };
    let lens = lens(1.5, 1.4);
    let sum =
        |text_at, hidden| Some(seen(scene(text_at, hidden), Some(&lens), Smoothing::None)?.sum());
    let before = require_gpu!(sum(1.0, true));
    let behind = sum(1.5, true).expect("a GPU");
    let in_front = sum(1.5, false).expect("a GPU");
    assert!(
        behind < 0.02 * before,
        "the sprite hides the text: {behind} of {before}"
    );
    assert!(
        in_front > 0.8 * before,
        "nothing hides this text: {in_front} of {before}"
    );
}

// REQ-RND-100, criterion 3
#[test]
fn req_rnd_100_a_sprite_before_a_blurred_background_adds_only_its_own_light() {
    // A lamp far behind the focus is a large disc. A black flake before the focus lies over it.
    let scene = |light: Option<f32>| {
        let mut scene = dark();
        let pixel = pixel_at(20.0, SIZE.1);
        let size = Vec3::new(2.5 * pixel, 2.5 * pixel, 0.01);
        scene.cube(Vec3::new(0.0, 0.0, -20.0), size, lamp());
        if let Some(light) = light {
            let near = Vec3::new(0.0, 0.0, -0.6);
            add(
                &mut scene,
                &square(12.0 * pixel_at(0.6, SIZE.1), light),
                near,
            );
        }
        scene
    };
    let lens = lens(1.5, 1.4);
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        let seen = |light| seen(scene(light), Some(&lens), smoothing);
        let disc = require_gpu!(seen(None));
        let [black, white] = [0.0, 1.0].map(|light| seen(Some(light)).expect("a GPU"));
        let middle = |light: &Light| light.around(SIZE.0 as usize / 2, SIZE.1 as usize / 2, 3);
        // The flake covers its area as a part of that of its blur.
        let radius = expected_of_sprite(&lens, 0.6) * SIZE.1 as f32 / 2.0;
        let cover = 144.0 / (std::f32::consts::PI * radius * radius);
        let through = middle(&black) / middle(&disc);
        let what = format!("{smoothing:?}, {cover} covered");
        assert!((through - (1.0 - cover)).abs() < 0.03, "{what}: {through}");
        let added = middle(&white) - middle(&black);
        assert!((added / cover - 1.0).abs() < 0.08, "{what}: {added} added");
        // Away from the flake the disc has the same edge.
        let apart = (disc.sum() - black.sum()) / disc.sum();
        assert!(apart < cover + 0.03, "{what}: {apart} of the disc is gone");
    }
}

// REQ-RND-100, criterion 6
#[test]
fn req_rnd_100_without_a_lens_sprites_cost_and_look_as_before() {
    let mut scene = dark();
    add(&mut scene, &square(0.3, 1.0), Vec3::new(0.1, 0.05, -1.5));
    let mut renderer = require_gpu!(open(&scene, &config(Smoothing::Temporal), SIZE));
    let passes = |renderer: &mut HeadlessRenderer| -> Vec<String> {
        let times = renderer.measure_passes().expect("a frame is drawn");
        times.into_iter().map(|pass| pass.name).collect()
    };
    let before = renderer.render(8).expect("a frame is drawn");
    let order = passes(&mut renderer);
    assert!(order.iter().any(|name| name == "sprites"), "{order:?}");
    assert!(order.iter().all(|name| name != "lens"), "{order:?}");

    // With a lens they come after it, and when it goes everything is as it was.
    let scene = seen_through(scene, &lens(3.0, 1.4));
    let mut renderer = open(&scene, &config(Smoothing::Temporal), SIZE).expect("a GPU");
    renderer.render(2).expect("a frame is drawn");
    let with = passes(&mut renderer);
    let place = |name: &str| with.iter().position(|pass| pass == name);
    assert!(place("lens") < place("sprites"), "{with:?}");
    assert!(place("sprites") < place("taa"), "{with:?}");
    let world = renderer.world_mut();
    let mut cameras = world.query::<(Entity, &CameraLens)>();
    let cameras: Vec<Entity> = cameras.iter(world).map(|(camera, _)| camera).collect();
    for camera in cameras {
        world.remove::<CameraLens>(camera);
    }
    renderer.render(1).expect("a frame is drawn");
    assert_eq!(passes(&mut renderer), order);
    let again = open_and_draw(&dark_with_square());
    assert!(again.expect("a GPU") == before, "the same bytes");
}

fn dark_with_square() -> TestScene {
    let mut scene = dark();
    add(&mut scene, &square(0.3, 1.0), Vec3::new(0.1, 0.05, -1.5));
    scene
}

fn open_and_draw(scene: &TestScene) -> Option<image::RgbaImage> {
    let mut renderer = open(scene, &config(Smoothing::Temporal), SIZE)?;
    Some(renderer.render(8).expect("a frame is drawn"))
}
