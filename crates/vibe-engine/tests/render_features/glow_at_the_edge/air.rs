//! The glow beside the picture in fog that has a depth for each colour (REQ-RND-159), and of a
//! lamp whose look stands for more air (REQ-RND-160): as inside the picture.

use super::*;
use vibe_engine::renderer::fog::{FogCurve, FogKnot, FogMode, FogSettings};
use vibe_engine::renderer::{LookAir, SurfaceLook, SurfaceLooks};

/// Black fog that is not lit, of a curve that has `depth` from 1 m on.
fn dark_fog(scene: &mut TestScene, depth: [f32; 3]) {
    let knots = vec![FogKnot::new(1.0, depth), FogKnot::new(2.0, depth)];
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::Curve,
        color: [0.0; 3],
        lit: false,
        curve: FogCurve { knots, away: None },
        ..FogSettings::default()
    };
    let entity = scene.doc.spawn("Fog");
    entity.component("FogSettings", &fog).build();
}

/// What the fog leaves of the glow of a light of `clear`, read in green where the light is
/// `outside` pixels past the edge. `far` is a place where it gives the picture nothing.
fn left(
    way: Way,
    views: [&dyn Fn() -> Option<HeadlessRenderer>; 2],
    places: (f32, f32),
) -> Option<f32> {
    Some(left_of_each(way, views, places)?[1])
}

/// The same for red, green and blue.
fn left_of_each(
    way: Way,
    [clear, foggy]: [&dyn Fn() -> Option<HeadlessRenderer>; 2],
    (outside, far): (f32, f32),
) -> Option<[f32; 3]> {
    let glows = |view: &dyn Fn() -> Option<HeadlessRenderer>| {
        let read = |place: f32| Some(glow_read(way, &mut view()?, &[place], sums)[0]);
        let (seen, none) = (read(outside)?, read(far)?);
        Some([0, 1, 2].map(|c| seen[c] - none[c]))
    };
    let clear = glows(clear)?;
    let least = clear.into_iter().fold(f32::INFINITY, f32::min);
    assert!(least > 10.0, "the light glows into the picture: {clear:?}");
    let foggy = glows(foggy)?;
    Some([0, 1, 2].map(|c| foggy[c] / clear[c]))
}

// REQ-RND-159: this fog takes the red of the sun and none of its green and blue. So the glow
// beside the picture is as without the fog in green and blue, and has no red: of the red
// exp(-8) comes through, 0.0003, which a picture of 8 bits does not tell from none.
#[test]
fn req_rnd_159_fog_that_takes_the_red_of_the_sun_leaves_its_glow_beside_the_picture() {
    let mut red_gone = sun::scene();
    dark_fog(&mut red_gone, [8.0, 0.0, 0.0]);
    let views: [&dyn Fn() -> Option<HeadlessRenderer>; 2] =
        [&|| sun::view(&sun::scene()), &|| sun::view(&red_gone)];
    let [red, beside, blue] = require_gpu!(left_of_each(sun::SUN, views, (10.0, 137.0)));
    println!("{beside} of the green glow of the sun is left beside the picture");
    println!("{red} of the red and {blue} of the blue");
    assert!((beside - 1.0).abs() < 0.12, "{beside} of the green glow");
    assert!((blue - 1.0).abs() < 0.12, "{blue} of the blue glow");
    assert!(red.abs() < 0.01, "{red} of the red glow");
}

// REQ-RND-160: the air of a look takes of a lamp beside the picture what it takes inside. The
// curve of the fog has no depth, so the air of the look is all there is.
#[test]
fn req_rnd_160_the_air_of_a_look_hides_a_lamp_beside_the_picture_as_it_does_inside() {
    let lamp = || glowing(Vec3::ONE, LIGHT);
    let mut deep = WAY.scene(Material {
        look: Some("deep".to_owned()),
        ..lamp()
    });
    dark_fog(&mut deep, [0.0; 3]);
    let look = SurfaceLook {
        bands: false,
        air: Some(LookAir {
            depth: [2.0; 3],
            away: None,
        }),
        ..SurfaceLook::named("deep")
    };
    let looks = SurfaceLooks {
        looks: vec![look],
        default_look: None,
    };
    let entity = deep.doc.spawn("Looks");
    entity.component("SurfaceLooks", &looks).build();
    let plain = WAY.scene(lamp());
    let views: [&dyn Fn() -> Option<HeadlessRenderer>; 2] =
        [&|| WAY.renderer_of(&plain, only_glow()), &|| {
            WAY.renderer_of(&deep, only_glow())
        }];
    let inside = require_gpu!(left(WAY, views, (-4.0 * WAY.size, 1e6)));
    let beside = left(WAY, views, (WAY.size, 1e6)).expect("a GPU");
    println!("of the glow of the lamp: {inside} inside, {beside} beside the picture");
    assert!((0.05..0.3).contains(&inside), "{inside} comes through");
    // Beside the picture, only the light above white counts: 12.5 of 100, and not 13.5.
    assert!((beside / inside - 1.0).abs() < 0.12, "{inside}, {beside}");
}
