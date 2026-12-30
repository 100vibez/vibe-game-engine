//! A probe that is at rest when the air of its scene changes: the fog (REQ-RND-159) or the air
//! that a look stands for (REQ-RND-160). It is drawn again with the new air, and rests then.
//! Air that the fog of the scene does not read leaves it at rest.

use super::*;
use crate::clear_air::largest;
use image::Rgba32FImage;
use vibe_engine::renderer::fog::{FogCurve, FogKnot, FogMode, FogSettings};
use vibe_engine::renderer::{LookAir, SurfaceLook, SurfaceLooks};

/// The optical depth of the fog 3 m from an eye, as far as the probe is from a wall, and of
/// the air that the look of the walls stands for.
#[derive(Clone, Copy)]
struct Air {
    fog: f32,
    look: f32,
}

impl Air {
    /// Black fog of a curve that is not lit.
    fn fog(self) -> FogSettings {
        FogSettings {
            enabled: true,
            mode: FogMode::Curve,
            color: [0.0; 3],
            lit: false,
            curve: FogCurve {
                knots: vec![FogKnot::new(3.0, [self.fog; 3])],
                away: None,
            },
            ..FogSettings::default()
        }
    }

    fn looks(self) -> SurfaceLooks {
        deep(self.look, None)
    }

    /// The glowing room in this air, with a mirror floor and a probe.
    fn room(self) -> (TestScene, Option<HeadlessRenderer>) {
        room_in(&self.fog(), &self.looks())
    }

    /// Gives a scene that runs this air.
    fn change(self, renderer: &mut HeadlessRenderer) {
        give(renderer, &self.fog(), &self.looks());
    }
}

/// The look of the walls: no bands, the air `depth` and, away from the sun, `away`.
fn deep(depth: f32, away: Option<f32>) -> SurfaceLooks {
    let air = LookAir {
        depth: [depth; 3],
        away: away.map(|away| [away; 3]),
    };
    let look = SurfaceLook {
        bands: false,
        air: Some(air),
        ..SurfaceLook::named("deep")
    };
    SurfaceLooks {
        looks: vec![look],
        default_look: None,
    }
}

/// The glowing room in a fog, with a mirror floor and a probe. Its walls name the look "deep".
fn room_in(fog: &FogSettings, looks: &SurfaceLooks) -> (TestScene, Option<HeadlessRenderer>) {
    let deep = |colour| Material {
        look: Some("deep".to_owned()),
        ..glow(colour)
    };
    let walls = [BLUE, RED, GREEN, GREY, GREY].map(deep);
    let mut scene = room((EYE, TARGET), metal(0.05), walls);
    room_probe(&mut scene);
    let entity = scene.doc.spawn("Fog");
    entity.component("FogSettings", fog).build();
    let entity = scene.doc.spawn("Looks");
    entity.component("SurfaceLooks", looks).build();
    let renderer = lit_by_sky(&scene, RenderConfig::default());
    (scene, renderer)
}

/// Gives a scene that runs another fog and other looks.
fn give(renderer: &mut HeadlessRenderer, fog: &FogSettings, looks: &SurfaceLooks) {
    let world = renderer.world_mut();
    world.insert_resource(fog.clone());
    let mut kept = world.query::<&mut SurfaceLooks>();
    for mut kept in kept.iter_mut(world) {
        *kept = looks.clone();
    }
}

/// The mirror image of the red wall in a scene at rest whose air changes from `before` to
/// `after` is that of a scene which began with `after`, and the probe rests again.
fn the_probe_follows(before: Air, after: Air) {
    let (scene, kept) = before.room();
    let mut kept = require_gpu!(kept);
    let wall = mirrored(scene.eye, Vec3::new(-HALF, 1.5, -1.0));
    let image = |renderer: &mut HeadlessRenderer, name: &str| {
        light_at(&scene, &shoot(renderer, SETTLED, name), wall)
    };
    let was = image(&mut kept, "air_before");
    let rest = kept.frame_counts().draw_calls;
    after.change(&mut kept);
    let now = image(&mut kept, "air_changed");
    let mut fresh = after.room().1.expect("a GPU");
    let fresh = image(&mut fresh, "air_fresh");
    println!("the image was {was}, is {now}, and {fresh} in a scene that began so");
    assert!(!near(was, fresh, 0.2), "the air is seen: {was}, {fresh}");
    assert!(
        now.is_finite() && near(now, fresh, 0.02),
        "{now}, drawn anew {fresh}"
    );
    // The image is that of the red wall, which only the probe gives the floor: without a
    // probe the floor mirrors the sky, which is grey and darker in more air as well.
    for (when, image) in [("at first", was), ("drawn anew", fresh)] {
        let others = image.y.max(image.z);
        assert!(
            image.is_finite() && others > 0.0 && image.x > 5.0 * others,
            "{when} the floor mirrors the red wall: {image}"
        );
    }
    for frame in 0..30 {
        kept.run(1).expect("a frame should render");
        let draws = kept.frame_counts().draw_calls;
        assert_eq!(draws, rest, "frame {frame} draws {draws}, at rest {rest}");
    }
}

#[test]
fn req_rnd_159_a_probe_at_rest_is_drawn_again_when_the_curve_of_the_fog_changes() {
    let before = Air {
        fog: 0.5,
        look: 0.3,
    };
    the_probe_follows(before, Air { fog: 2.0, ..before });
}

#[test]
fn req_rnd_160_a_probe_at_rest_is_drawn_again_when_the_air_of_a_look_changes() {
    let before = Air {
        fog: 0.5,
        look: 0.3,
    };
    the_probe_follows(
        before,
        Air {
            look: 2.0,
            ..before
        },
    );
}

/// The same fog with other numbers where a curve reads none (REQ-RND-159, criterion 3).
fn with_other_numbers_that_a_curve_ignores(fog: FogSettings) -> FogSettings {
    FogSettings {
        density: 0.25,
        start: 3.0,
        end: 9.0,
        height_falloff: 0.4,
        base_height: 1.0,
        clear_distance: 2.0,
        anisotropy: 0.1,
        ..fog
    }
}

/// The most draws of a frame in 30 frames, each of which is given `fog` anew.
fn most_draws(renderer: &mut HeadlessRenderer, fog: &FogSettings) -> u64 {
    let draws = (0..30).map(|_| {
        renderer.world_mut().insert_resource(fog.clone());
        renderer.run(1).expect("a frame should render");
        renderer.frame_counts().draw_calls
    });
    draws.max().expect("frames")
}

/// A probe at rest is drawn with the fog that is drawn. Numbers of the fog that its mode does
/// not read change no picture, so they leave the probe at rest and its image as it is, and so
/// does the same fog given again in every frame. A depth of the curve draws it again.
#[test]
fn req_rnd_159_a_probe_stays_at_rest_when_numbers_that_the_curve_ignores_change() {
    let air = Air {
        fog: 0.5,
        look: 0.3,
    };
    let (scene, kept) = air.room();
    let mut kept = require_gpu!(kept);
    let wall = mirrored(scene.eye, Vec3::new(-HALF, 1.5, -1.0));
    let was = light_at(&scene, &shoot(&mut kept, SETTLED, "air_at_rest"), wall);
    let rest = kept.frame_counts().draw_calls;
    let again = most_draws(&mut kept, &air.fog());
    assert_eq!(again, rest, "the same fog given again in each frame");
    let other = with_other_numbers_that_a_curve_ignores(air.fog());
    let ignored = most_draws(&mut kept, &other);
    assert_eq!(ignored, rest, "numbers that the curve ignores");
    let now = light_at(&scene, &shoot(&mut kept, 1, "air_ignored"), wall);
    println!("the image was {was} at {rest} draws, and is {now} at {ignored} at most");
    assert_eq!(now, was, "the image of the red wall stays as it is");
    let thicker = Air { fog: 2.0, ..air };
    let read = most_draws(
        &mut kept,
        &with_other_numbers_that_a_curve_ignores(thicker.fog()),
    );
    assert!(read > rest, "a depth of the curve draws the probe: {read}");
    let changed = light_at(&scene, &shoot(&mut kept, 1, "air_read"), wall);
    assert!(
        !near(changed, was, 0.2),
        "the air is seen: {was}, {changed}"
    );
}

/// What the frames after a change show beside the picture of the scene at rest.
struct Watched {
    /// The draws of each frame.
    draws: Vec<u64>,
    /// The frames that differ from the picture at rest in red, green or blue of a pixel.
    differ: usize,
    /// The most pixels that differ in one frame, and the largest difference of a channel.
    pixels: usize,
    largest: f32,
    /// The red of the image of the red wall on the floor in each frame.
    red: Vec<f32>,
}

/// Draws 15 frames and compares each with `still`.
fn watch(renderer: &mut HeadlessRenderer, scene: &TestScene, still: &Rgba32FImage) -> Watched {
    let wall = mirrored(scene.eye, Vec3::new(-HALF, 1.5, -1.0));
    let mut seen = Watched {
        draws: Vec::new(),
        differ: 0,
        pixels: 0,
        largest: 0.0,
        red: Vec::new(),
    };
    for _ in 0..15 {
        let now = renderer.render_hdr(1).expect("a frame should render");
        seen.draws.push(renderer.frame_counts().draw_calls);
        let pairs = still.pixels().zip(now.pixels());
        let pixels = pairs.filter(|(a, b)| a.0[..3] != b.0[..3]).count();
        seen.differ += usize::from(pixels > 0);
        seen.pixels = seen.pixels.max(pixels);
        seen.largest = seen.largest.max(largest(still, &now));
        seen.red.push(light_at(scene, &now, wall).x);
    }
    seen
}

/// A probe at rest in `fog` stays at rest when the looks change from the first of `looks` to
/// the second, which differs in air that this fog does not read: every frame has the draws of
/// the scene at rest, and no pixel changes. The control is the third, which differs from the
/// second in air that the fog `drawn` reads: there the probe is drawn again and the picture
/// changes.
fn the_probe_rests_for_air_that_is_not_read(
    fog: &FogSettings,
    drawn: &FogSettings,
    [before, unread, read]: [SurfaceLooks; 3],
) {
    let (scene, kept) = room_in(fog, &before);
    let mut kept = require_gpu!(kept);
    let still = shoot(&mut kept, SETTLED + 4, "unread_air_at_rest");
    let rest = kept.frame_counts().draw_calls;
    let idle = watch(&mut kept, &scene, &still);
    println!("at rest {rest} draws, then {:?}", idle.draws);
    assert!(idle.draws.iter().all(|draws| *draws == rest), "not at rest");
    assert_eq!(idle.differ, 0, "the frames of a scene at rest are the same");
    give(&mut kept, fog, &unread);
    let after = watch(&mut kept, &scene, &still);
    println!(
        "air that is not read: draws {:?}; {} frames differ, at most {} pixels, by {}; red {:?}",
        after.draws, after.differ, after.pixels, after.largest, after.red
    );
    assert!(
        after.draws.iter().all(|draws| *draws == rest),
        "the probe is drawn again for air that is not read: {:?}, at rest {rest}",
        after.draws
    );
    assert_eq!(after.differ, 0, "air that is not read changes a pixel");
    give(&mut kept, drawn, &unread);
    let still = shoot(&mut kept, SETTLED + 4, "unread_air_in_fog");
    let rest = kept.frame_counts().draw_calls;
    give(&mut kept, drawn, &read);
    let after = watch(&mut kept, &scene, &still);
    println!(
        "air that is read: at rest {rest} draws, then {:?}; {} frames differ, by {}; red {:?}",
        after.draws, after.differ, after.largest, after.red
    );
    let most = after.draws.iter().max().expect("frames");
    assert!(*most > rest, "air that is read draws the probe: {most}");
    assert!(after.differ > 0, "air that is read is seen");
}

/// REQ-RND-160, criterion 5: without fog a look with air changes no pixel, so its air is no
/// reason to draw a probe again. The control is the same change in fog that is drawn.
#[test]
fn req_rnd_160_a_probe_stays_at_rest_when_the_air_of_a_look_changes_without_fog() {
    let curve = Air {
        fog: 0.5,
        look: 0.3,
    }
    .fog();
    let off = FogSettings {
        enabled: false,
        ..curve.clone()
    };
    let looks = [(0.3, 0.3), (2.0, 0.3), (0.3, 0.3)];
    let looks = looks.map(|(depth, away)| deep(depth, Some(away)));
    the_probe_rests_for_air_that_is_not_read(&off, &curve, looks);
}

/// REQ-RND-160, criterion 3: the air away from the sun counts in fog that has a second colour.
/// In fog of one colour it is not read, and is no reason to draw a probe again. The control is
/// the air towards the sun, which that fog reads.
#[test]
fn req_rnd_160_a_probe_stays_at_rest_when_air_away_from_the_sun_changes_in_fog_of_one_colour() {
    let curve = Air {
        fog: 0.5,
        look: 0.3,
    }
    .fog();
    let looks = [(0.3, 0.3), (0.3, 2.0), (2.0, 2.0)];
    let looks = looks.map(|(depth, away)| deep(depth, Some(away)));
    the_probe_rests_for_air_that_is_not_read(&curve, &curve, looks);
}
