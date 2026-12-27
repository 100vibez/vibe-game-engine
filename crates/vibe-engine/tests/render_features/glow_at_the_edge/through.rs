//! The glow of what is seen through at the edge of the picture: sprites and transparent bodies.

use super::*;
use crate::sprites::tiles::{files, layer};
use crate::texture_settings::reader;
use vibe_engine::core::Transform;
use vibe_engine::renderer::{Sprite, SpriteFacing};

/// White squares of `size` pixels, `strength` times as bright as white, that cover `cover` of what
/// is behind them.
pub(super) fn square(size: f32, strength: f32, cover: f32) -> Sprite {
    Sprite {
        color: Vec3::splat(strength).extend(cover).into(),
        pixels_per_unit: WAY.focal() / (size * DISTANCE),
        facing: SpriteFacing::Camera,
        ..Sprite::default()
    }
}

/// `sprite` straight ahead, `nearer` metres before the lamp.
fn add(scene: &mut TestScene, sprite: &Sprite, nearer: f32) {
    let entity = scene.doc.spawn("Sprite");
    let entity = entity.position_vec(Vec3::NEG_Z * (DISTANCE - nearer));
    entity.component("Sprite", sprite).build();
}

/// The dark, without the ball.
fn dark() -> TestScene {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene
}

pub(super) fn with_sprite(sprite: &Sprite) -> TestScene {
    let mut scene = dark();
    add(&mut scene, sprite, 0.0);
    scene
}

/// The most of the glow that may come or go in one frame here. A square has whole columns of pixels
/// that cross the edge at once, and one of a few pixels changes as much in the middle of the picture.
const MOST: f32 = 0.12;

/// The glow of a scene goes and comes as that of a solid lamp does. Temporal smoothing leaves more
/// light to what is seen through than to a solid lamp while it is in the picture, so a smaller part
/// is left.
fn scene_goes_evenly(what: &str, way: Way, views: Option<Views>) {
    let mut views = require_gpu!(views);
    let places = way.places();
    let out = glow(way, &mut views, &places);
    let back: Vec<f32> = places.iter().rev().copied().collect();
    let into = glow(way, &mut views, &back);
    let past = way.size + 1.0;
    for (name, places, light) in [("out", &places, out), ("in", &back, into)] {
        let step = largest_step(&light);
        let [inside, just_out] = [-past, past].map(|place| at(places, &light, place));
        let far = at(places, &light, 1e6);
        let left = just_out / inside;
        println!("{what}, {name}: at once: {step:.3}, just out {left:.3}");
        assert!(inside > 10.0, "{what}, {name}: it glows: {inside}");
        assert!(step <= MOST, "{what}, {name}: {step} at once");
        assert!(left >= 0.2, "{what}, {name}: {left} is left just outside");
        assert!(far <= 0.01 * inside, "{what}, {name}: {far} is left");
    }
}

const SPARK: Way = Way {
    size: 3.0,
    step: 0.8,
    ..WAY
};

// REQ-RND-111, criteria 1 and 2
#[test]
fn req_rnd_111_a_sprite_goes_over_the_edge_evenly() {
    for (what, way) in [("a sprite", SMALL), ("a spark", SPARK)] {
        let scene = with_sprite(&square(way.size, LIGHT, 1.0));
        scene_goes_evenly(what, way, way.renderer_of(&scene, only_glow()));
    }
}

// REQ-RND-111, criteria 1 and 2: each is below white, and they are above it together.
#[test]
fn req_rnd_111_thin_sprites_over_each_other_go_over_the_edge_evenly() {
    let mut scene = dark();
    for i in 0..16 {
        add(&mut scene, &square(SMALL.size, 9.0, 0.1), 0.02 * i as f32);
    }
    scene_goes_evenly("a flame", SMALL, SMALL.renderer_of(&scene, only_glow()));
}

// REQ-RND-111, criteria 1 and 2
#[test]
fn req_rnd_111_a_transparent_body_goes_over_the_edge_evenly() {
    for (what, way) in [("a ball", SMALL), ("a small ball", SPARK)] {
        let mut lamp = glowing(Vec3::ONE, LIGHT);
        lamp.base_color.w = 0.5;
        scene_goes_evenly(what, way, way.renderer_of(&way.scene(lamp), only_glow()));
    }
}

// REQ-RND-111, criteria 1 and 2
#[test]
fn req_rnd_111_a_layer_of_tiles_goes_over_the_edge_evenly() {
    let mut views = require_gpu!(SMALL.renderer_of(&dark(), only_glow()));
    let side = SMALL.size / WAY.focal() * DISTANCE;
    for view in &mut views {
        let mut tiles = layer(side);
        tiles.color = Vec3::splat(LIGHT).extend(1.0).into();
        let place = Vec3::new(-side / 2.0, side / 2.0, -DISTANCE);
        view.world_mut().insert_resource(reader(&files("1")));
        view.world_mut()
            .spawn((tiles, Transform::from_position(place)));
    }
    scene_goes_evenly("a tile", SMALL, Some(views));
}

/// The glow of a scene with its middle `outside` pixels past the edge.
fn glow_at(scene: &TestScene, outside: f32) -> Option<f32> {
    let mut views = WAY.renderer_of(scene, only_glow())?;
    Some(glow(WAY, &mut views, &[outside])[0])
}

// REQ-RND-111, criterion 3: what is before a lamp hides the same part of it beside the picture as
// it does in it.
#[test]
fn req_rnd_111_what_is_before_a_lamp_hides_it_beside_the_picture_too() {
    let lamps = [
        ("a ball", WAY.scene(glowing(Vec3::ONE, LIGHT))),
        ("a sprite", with_sprite(&square(WAY.size, LIGHT, 1.0))),
    ];
    for (what, lamp) in &lamps {
        let glow_with = |change: &dyn Fn(&mut TestScene), outside| {
            let mut scene = TestScene {
                doc: lamp.doc.clone(),
                ..*lamp
            };
            change(&mut scene);
            glow_at(&scene, outside)
        };
        let half = |scene: &mut TestScene| add(scene, &square(60.0, 0.0, 0.5), 1.0);
        let wall = |scene: &mut TestScene| add(scene, &square(60.0, 0.0, 1.0), 1.0);
        let solid = |scene: &mut TestScene| {
            let wall = Vec3::new(3.0, 3.0, 0.1);
            scene.cube(Vec3::NEG_Z * (DISTANCE - 1.0), wall, matte(0.0, 0.0, 0.0));
        };
        let plain = require_gpu!(glow_with(&|_| {}, WAY.size));
        let part =
            |change: &dyn Fn(&mut TestScene)| glow_with(change, WAY.size).expect("a GPU") / plain;
        let (half, wall, solid) = (part(&half), part(&wall), part(&solid));
        println!("{what} behind a half: {half:.3}, a wall {wall:.3}, a solid one {solid:.3}");
        assert!((half - 0.5).abs() < 0.03, "{what}: {half} of the glow");
        assert!(wall < 0.01, "{what}: {wall} through a sprite");
        assert!(solid < 0.01, "{what}: {solid} through a wall");
    }
}

// REQ-RND-111, criterion 3
#[test]
fn req_rnd_111_a_transparent_body_hides_its_part_of_a_lamp() {
    let lamp = || glowing(Vec3::ONE, LIGHT);
    let pane = |scene: &mut TestScene| {
        let mut pane = matte(0.0, 0.0, 0.0);
        pane.base_color.w = 0.5;
        let size = Vec3::new(3.0, 3.0, 0.02);
        scene.cube(Vec3::NEG_Z * (DISTANCE - 1.0), size, pane);
    };
    let half = require_gpu!(WAY.just_outside(pane, lamp()));
    println!("a ball behind a half: {half:.3}");
    assert!((half - 0.5).abs() < 0.03, "{half} of the glow");
}

// REQ-RND-111, criterion 1: beside the picture it is as bright as a solid one that sends out as
// much.
#[test]
fn req_rnd_111_a_transparent_body_glows_as_a_solid_one_does() {
    let mut half = glowing(Vec3::ONE, LIGHT);
    half.base_color.w = 0.5;
    let solid = glowing(Vec3::ONE, LIGHT / 2.0);
    for outside in [13.0, 20.0] {
        let [half, solid] = [&half, &solid].map(|lamp| glow_at(&WAY.scene(lamp.clone()), outside));
        let (half, solid) = (require_gpu!(half), solid.expect("a GPU"));
        println!("{outside} pixels outside: {half:.1} of {solid:.1}");
        assert!(
            (half / solid - 1.0).abs() < 0.02,
            "{outside}: {half} of {solid}"
        );
    }
}

// REQ-RND-111, criterion 3: what is seen through does not cover a lamp that is before it. A lamp of
// a few pixels is drawn wider than it is.
#[test]
fn req_rnd_111_what_is_behind_a_lamp_does_not_cover_it() {
    for way in [SPARK, WAY] {
        let plain = way.scene(glowing(Vec3::ONE, LIGHT));
        let mut wall = way.scene(glowing(Vec3::ONE, LIGHT));
        add(&mut wall, &square(60.0, 0.0, 1.0), -1.0);
        let mut pane = way.scene(glowing(Vec3::ONE, LIGHT));
        let mut glass = matte(0.0, 0.0, 0.0);
        glass.base_color.w = 0.5;
        let size = Vec3::new(3.0, 3.0, 0.02);
        pane.cube(Vec3::NEG_Z * (DISTANCE + 1.0), size, glass);
        let seen = |scene: &TestScene| {
            let mut views = way.renderer_of(scene, only_glow())?;
            Some(glow(way, &mut views, &[WAY.size])[0])
        };
        let plain = require_gpu!(seen(&plain));
        let [wall, pane] = [&wall, &pane].map(|scene| seen(scene).expect("a GPU") / plain);
        println!(
            "{} pixels, before a sprite: {wall:.3}, a pane: {pane:.3}",
            way.size
        );
        assert!(
            (wall - 1.0).abs() < 0.03 && (pane - 1.0).abs() < 0.03,
            "{wall} {pane}"
        );
    }
}
