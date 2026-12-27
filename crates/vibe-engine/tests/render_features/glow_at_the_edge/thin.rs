//! Long thin bodies that glow beside the picture: a tube, a strip, a line of a sign.

use super::*;

/// A glowing bar 60 pixels long and `wide` pixels thick, turned by `degrees` from upright.
fn bar(way: Way, wide: f32, degrees: f32) -> TestScene {
    let mut scene = way.scene(matte(0.0, 0.0, 0.0));
    let pixel = DISTANCE / way.focal();
    let size = Vec3::new(wide, 60.0, wide) * pixel;
    scene
        .doc
        .spawn("Bar")
        .position_vec(Vec3::NEG_Z * DISTANCE)
        .rotation(Quat::from_rotation_z(degrees.to_radians()))
        .scale(size.x, size.y, size.z)
        .mesh_cube()
        .material(glowing(Vec3::ONE, LIGHT))
        .build();
    scene
}

// REQ-RND-106, criteria 3 and 10: a thin body loses its glow no more at once than one of 12 pixels.
//
// An upright bar passes the samples of a pixel with its whole length at once. Without the smoothing
// over time its glow falls in stairs of 0.11, and by nothing between them. By its way alone it falls
// by about 0.015 in a frame.
#[test]
fn req_rnd_106_a_thin_bar_leaves_as_evenly_as_a_wide_one() {
    let mut worse = Vec::new();
    for (name, up, degrees, most) in [
        ("upright", false, 0.0, 0.035),
        ("level", true, 90.0, 0.03),
        ("slanted", false, 45.0, 0.02),
        ("slanted, above", true, 45.0, 0.02),
    ] {
        for wide in [1.3, 2.3, 3.4, 6.0, 12.0] {
            let step = 0.1;
            let way = Way { step, up, ..ACROSS };
            let scene = bar(way, wide, degrees);
            let mut view = require_gpu!(way.renderer_of(&scene, only_glow()));
            let places: Vec<f32> = (0..=20).map(|i| 12.0 + i as f32 * step).collect();
            let at_once = largest_step(&glow(way, &mut view, &places));
            println!("{name}, {wide} pixels: {at_once:.3} of the glow at once");
            if at_once > most {
                worse.push((name, wide, at_once));
            }
        }
    }
    assert!(worse.is_empty(), "at once: {worse:?}");
}
