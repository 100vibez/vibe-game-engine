//! Scratch measurement for the decal study (#818), not for merging: the trail that temporal
//! anti-aliasing leaves when the material of a still surface changes at once, which is what a
//! decal that moves does to the pixels it leaves. The floor is a grid of tiles; the "decal" is
//! the colour of a block of them, and the move changes which block.

use crate::common::*;
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, RenderConfig, Smoothing};
use vibe_engine::scene::SceneBuilderExt;

const TILE: f32 = 0.5;
const TILES: i32 = 24;
const SIZE: (u32, u32) = (1920, 1080);
const AFTER: usize = 16;

fn scene() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
    for i in 0..TILES {
        for j in 0..TILES {
            let x = (i - TILES / 2) as f32 * TILE + TILE * 0.5;
            let z = (j - TILES / 2) as f32 * TILE + TILE * 0.5;
            scene
                .doc
                .spawn_plane()
                .position(x, 0.01, z)
                .scale(TILE, 1.0, TILE)
                .material(matte(0.5, 0.5, 0.5))
                .build();
        }
    }
    scene.sun(sun_light());
    scene
}

/// Whether a tile centre lies in the footprint of the decal at `place` (2 m square).
fn covered(p: Vec3, place: Option<f32>) -> bool {
    place.is_some_and(|x0| (p.x - x0).abs() < 1.0 && p.z.abs() < 1.0)
}

fn paint(r: &mut HeadlessRenderer, place: Option<f32>, colour: Vec4) {
    let world = r.world_mut();
    for (t, mut m) in world.query::<(&Transform, &mut Material)>().iter_mut(world) {
        if t.position.y < 0.005 {
            continue;
        }
        m.base_color = if covered(t.position, place) { colour } else { Vec4::new(0.5, 0.5, 0.5, 1.0) };
    }
}

fn camera_at(frame: usize, moving: bool) -> (Vec3, Quat) {
    let x = if moving { -1.0 + 0.02 * frame as f32 } else { 0.0 };
    let eye = Vec3::new(x, 4.0, 6.0);
    let view = look_at_mat4(eye, Vec3::ZERO, Vec3::Y).inverse();
    (eye, Quat::from_mat4(&view))
}

/// Frames 0..60 settle with the decal at x = -0.5; at frame 60 it moves to x = +0.5. Returns,
/// for each frame after the move, the share of the pixels that the decal left which differ by
/// more than 8 of 255 in any channel from the picture without the decal.
fn trail(moving: bool, colour: Vec4) -> Option<Vec<(f64, f64)>> {
    let config = RenderConfig { smoothing: Smoothing::Temporal, ..RenderConfig::default() };
    let s = scene();
    let mut with = s.renderer(&config)?;
    let mut without = s.renderer(&config)?;
    with.resize(SIZE.0, SIZE.1);
    without.resize(SIZE.0, SIZE.1);
    paint(&mut with, Some(-0.5), colour);
    paint(&mut without, None, colour);
    // The footprints in pixels: from still pictures without temporal smoothing.
    let mut shares = vec![];
    let mut left: Option<Vec<(bool, bool)>> = None;
    for frame in 0..60 + AFTER {
        let (eye, rot) = camera_at(frame, moving);
        with.move_camera(eye, rot);
        without.move_camera(eye, rot);
        if frame == 60 {
            paint(&mut with, Some(0.5), colour);
        }
        let a = with.render(1).expect("frame");
        let b = without.render(1).expect("frame");
        if frame < 60 {
            continue;
        }
        let mask = left.get_or_insert_with(|| footprint_left(&s, &config, eye, rot, colour));
        let (mut n, mut d, mut n2, mut d2) = (0usize, 0usize, 0usize, 0usize);
        for (i, (pa, pb)) in a.pixels().zip(b.pixels()).enumerate() {
            let (raw, inner) = mask[i];
            let differs = (0..3).any(|c| (pa.0[c] as i32 - pb.0[c] as i32).abs() > 8);
            if raw {
                n += 1;
                d += differs as usize;
            }
            if inner {
                n2 += 1;
                d2 += differs as usize;
            }
        }
        if !moving {
            // The mask of a still camera holds for every frame.
        } else {
            left = None;
        }
        shares.push((d as f64 / n.max(1) as f64, d2 as f64 / n2.max(1) as f64));
        println!("frame +{}: {d} of {n}; {d2} of {n2} at least {MARGIN} px from the new footprint", frame - 59);
    }
    Some(shares)
}

/// Pixels covered by the decal before the move and not after it, for this camera, from
/// pictures without temporal smoothing.
/// Pixels within this distance of the new footprint are its anti-aliased edge, not a trail.
const MARGIN: i32 = 2;

fn footprint_left(s: &TestScene, config: &RenderConfig, eye: Vec3, rot: Quat, colour: Vec4) -> Vec<(bool, bool)> {
    let plain = RenderConfig { smoothing: Smoothing::None, ..config.clone() };
    let shot = |place| {
        let mut r = s.renderer(&plain).expect("gpu");
        r.resize(SIZE.0, SIZE.1);
        paint(&mut r, place, colour);
        r.move_camera(eye, rot);
        r.render(4).expect("frame")
    };
    let (none, before, after) = (shot(None), shot(Some(-0.5)), shot(Some(0.5)));
    let diff = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| (0..3).any(|c| (a.0[c] as i32 - b.0[c] as i32).abs() > 8);
    let (w, h) = (SIZE.0 as i32, SIZE.1 as i32);
    let now: Vec<bool> = none.pixels().zip(after.pixels()).map(|(n, a)| diff(n, a)).collect();
    let near_now = |i: usize| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        (-MARGIN..=MARGIN).any(|dy| (-MARGIN..=MARGIN).any(|dx| {
            let (u, v) = (x + dx, y + dy);
            u >= 0 && v >= 0 && u < w && v < h && now[(v * w + u) as usize]
        }))
    };
    none.pixels()
        .zip(before.pixels())
        .enumerate()
        .map(|(i, (n, b))| {
            let left = diff(n, b) && !now[i];
            (left, left && !near_now(i))
        })
        .collect()
}

#[test]
#[ignore = "scratch measurement for #818"]
fn decal_trail_scratch() {
    for (name, colour) in [("dark stain", Vec4::new(0.08, 0.06, 0.05, 1.0)), ("light wear", Vec4::new(0.62, 0.6, 0.57, 1.0))] {
        for moving in [false, true] {
            let shares = trail(moving, colour).expect("a GPU");
            let raw: Vec<String> = shares.iter().map(|s| format!("{:.4}", s.0)).collect();
            let inner: Vec<String> = shares.iter().map(|s| format!("{:.4}", s.1)).collect();
            let cam = if moving { "moving" } else { "still" };
            println!("RESULT {name}, camera {cam}, all left pixels: {}", raw.join(" "));
            println!("RESULT {name}, camera {cam}, {MARGIN} px from the new footprint: {}", inner.join(" "));
        }
    }
}
