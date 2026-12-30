//! A probe that is at rest when the air of its scene changes: the fog (REQ-RND-159) or the air
//! that a look stands for (REQ-RND-160). It is drawn again with the new air, and rests then.

use super::*;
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
        let air = LookAir {
            depth: [self.look; 3],
            away: None,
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

    /// The glowing room in this air, with a mirror floor and a probe.
    fn room(self) -> (TestScene, Option<HeadlessRenderer>) {
        let deep = |colour| Material {
            look: Some("deep".to_owned()),
            ..glow(colour)
        };
        let walls = [BLUE, RED, GREEN, GREY, GREY].map(deep);
        let mut scene = room((EYE, TARGET), metal(0.05), walls);
        room_probe(&mut scene);
        let fog = scene.doc.spawn("Fog");
        fog.component("FogSettings", &self.fog()).build();
        let looks = scene.doc.spawn("Looks");
        looks.component("SurfaceLooks", &self.looks()).build();
        let renderer = lit_by_sky(&scene, RenderConfig::default());
        (scene, renderer)
    }

    /// Gives a scene that runs this air.
    fn change(self, renderer: &mut HeadlessRenderer) {
        let world = renderer.world_mut();
        world.insert_resource(self.fog());
        let mut looks = world.query::<&mut SurfaceLooks>();
        for mut looks in looks.iter_mut(world) {
            *looks = self.looks();
        }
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
    assert!(near(now, fresh, 0.02), "{now}, drawn anew {fresh}");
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
