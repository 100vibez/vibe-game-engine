//! What hides a small lamp just beside the picture, and what does not.
//!
//! A lamp of a few pixels is drawn wider there than it is (ADR-0187).

use super::*;
use vibe_engine::core::Transform;

/// A lamp of 3 pixels, which is 0.13 m wide.
const FAR: Way = Way { size: 3.0, ..WAY };

/// The part of its glow that a lamp of 3 pixels has, with a wall that is turned by `slant` degrees
/// to the line of sight and lies `before` metres before its middle. The lamp is past the right edge,
/// so less than 0 is a wall that gets farther away towards the picture, as a house along the way of
/// the camera does.
fn beside_a_slanted_wall(slant: f32, before: f32) -> Option<f32> {
    let slanted = |scene: &mut TestScene| {
        let turned = Quat::from_rotation_y(slant.to_radians());
        let front = Vec3::NEG_Z * (DISTANCE - before);
        let wall = scene.doc.spawn_cube().scale(6.0, 6.0, 0.02);
        let wall = wall.position_vec(front - turned * Vec3::Z * 0.01);
        wall.rotation(turned).material(matte(0.0, 0.0, 0.0)).build();
    };
    let way = FAR.in_each_frame();
    way.just_outside(slanted, glowing(Vec3::ONE, LIGHT))
}

const SLANTS: [f32; 9] = [0.0, 20.0, 30.0, 45.0, 60.0, -20.0, -30.0, -45.0, -60.0];

// REQ-RND-106, criterion 4: a small lamp is drawn wider than it is, and a wall hides it all the same.
#[test]
fn req_rnd_106_a_slanted_wall_hides_a_small_lamp_from_both_sides() {
    let _ = require_gpu!(beside_a_slanted_wall(0.0, 0.1));
    let walls = [0.15, 0.3]
        .into_iter()
        .flat_map(|m| SLANTS.map(|slant| (m, slant)));
    let mut shown = Vec::new();
    for (before, slant) in walls {
        let part = beside_a_slanted_wall(slant, before).expect("a GPU");
        println!("a wall {before} m before the lamp, {slant} degrees: {part:.3}");
        if part > 0.01 {
            shown.push((before, slant, part));
        }
    }
    assert!(shown.is_empty(), "comes through the wall: {shown:?}");
}

// REQ-RND-106, criterion 4: the wall that a lamp is on takes nothing from it.
#[test]
fn req_rnd_106_a_small_lamp_on_a_slanted_wall_keeps_its_glow() {
    let _ = require_gpu!(beside_a_slanted_wall(0.0, -0.1));
    let mut lost = Vec::new();
    for slant in SLANTS {
        // The wall is just behind the lamp, whose radius is 0.064 m.
        let behind = 0.07 / slant.to_radians().cos();
        let part = beside_a_slanted_wall(slant, -behind).expect("a GPU");
        println!("on a wall, {slant} degrees: {part:.3}");
        if (part - 1.0).abs() > 0.03 {
            lost.push((slant, part));
        }
    }
    assert!(lost.is_empty(), "not the whole glow: {lost:?}");
}

// REQ-RND-106, criterion 4: also something that is narrower than the lamp is drawn.
#[test]
fn req_rnd_106_a_narrow_post_hides_a_small_lamp() {
    let metre = WAY.focal() / DISTANCE;
    let mut parts = Vec::new();
    for wide in [6.0, 9.0, 12.0, 3.0] {
        let post = |scene: &mut TestScene| {
            let size = Vec3::new(wide / metre, 6.0, 0.02);
            scene.cube(Vec3::NEG_Z * (DISTANCE - 1.0), size, matte(0.0, 0.0, 0.0));
        };
        let part = require_gpu!(FAR
            .in_each_frame()
            .just_outside(post, glowing(Vec3::ONE, LIGHT)));
        println!("a post of {wide} pixels: {part:.3}");
        parts.push(part);
    }
    // At the edge of a post a part of the light counts, over 2 pixels, so one that is just as wide
    // as the lamp lets a little through.
    assert!(parts[..3].iter().all(|part| *part < 0.01), "{parts:?}");
    assert!(parts[3] < 0.2, "{parts:?}");
}

/// The most light that a lamp of 3 pixels brings into the picture in one frame, and as a part of
/// all its light, while the edge of a wall that moves by `step` pixels in a frame uncovers it. The
/// lamp is `outside` pixels past the edge.
fn most_at_once_from_behind_a_wall(outside: f32, step: f32) -> Option<[f32; 2]> {
    let way = Way {
        size: 3.0,
        ..ACROSS
    };
    let pixel = DISTANCE / way.focal();
    let mut scene = way.scene(glowing(Vec3::ONE, LIGHT));
    let wall = Vec3::new(6.0, 5.0, 0.02);
    scene.cube(Vec3::NEG_Z * (DISTANCE - 0.3), wall, matte(0.0, 0.0, 0.0));
    let mut view = way.renderer_of(&scene, only_glow())?;
    turn(&mut view, way.turned(outside));
    let edge_to = |view: &mut HeadlessRenderer, edge: f32| {
        let mut all = view.world_mut().query::<&mut Transform>();
        let all = all.iter_mut(view.world_mut());
        for mut place in all.filter(|place| place.scale.x == wall.x) {
            place.position.x = edge * pixel - wall.x / 2.0;
        }
    };
    edge_to(&mut view, 4.0);
    view.run(way.settling()).expect("frames should render");
    // Until the lamp is free, and until the smoothing of the picture has all of it.
    let light = (0..=(8.0 / step) as i32 + 24).map(|i| {
        edge_to(&mut view, 4.0 - step * i as f32);
        sum(&mut view)
    });
    let light: Vec<f32> = light.collect();
    let (first, last) = (light[0], light[light.len() - 1]);
    assert!(first < 0.01 * last, "hidden at first: {first} of {last}");
    let part = largest_step(&light);
    let most = light.iter().copied().fold(0.0, f32::max);
    Some([part * most, part])
}

// REQ-RND-106, criteria 1 and 4: a small lamp beside the picture that comes out from behind a wall
// changes the picture less in a frame than one in the picture does, also as a part of its own glow.
#[test]
fn req_rnd_106_a_small_lamp_comes_out_from_behind_a_wall_evenly() {
    let mut worse = Vec::new();
    for step in [0.1, 1.0, 4.0] {
        let beside = require_gpu!(most_at_once_from_behind_a_wall(WAY.size, step));
        for outside in [-WAY.size, -100.0] {
            let inside = most_at_once_from_behind_a_wall(outside, step).expect("a GPU");
            println!(
                "{step} pixels in a frame, at most: beside {beside:.3?}, {outside} {inside:.3?}"
            );
            if beside[0] > inside[0] || beside[1] > inside[1] {
                worse.push((step, outside, inside, beside));
            }
        }
        assert!(beside[1] < 0.16, "{beside:?} of its own light at once");
    }
    assert!(worse.is_empty(), "more than in the picture: {worse:?}");
}
