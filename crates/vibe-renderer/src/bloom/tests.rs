use glam::{Mat4, Vec2, Vec3};

use super::beside::{Band, Canvas, LEAST_WIDTH};
use super::settings::{border, level_weights};
use super::*;

fn sum(weights: &[f32]) -> f32 {
    weights.iter().sum()
}

#[test]
fn the_default_is_the_five_equal_levels_of_1080_lines() {
    let weights = level_weights(1080, BloomSettings::default().width);
    assert_eq!(weights.len(), 5);
    assert!(
        weights.iter().all(|w| (w - 0.2).abs() < 1e-6),
        "{weights:?}"
    );
}

// REQ-RND-097, criterion 1
#[test]
fn req_rnd_097_twice_the_height_or_the_width_moves_the_levels_by_one() {
    let moved = [level_weights(2160, 4.5), level_weights(1080, 9.0)];
    for weights in moved {
        assert_eq!(weights.len(), 6);
        assert!(weights[0].abs() < 1e-6, "{weights:?}");
        assert!((weights[5] - 0.2).abs() < 1e-6, "{weights:?}");
    }
}

// REQ-RND-097, criterion 2
#[test]
fn req_rnd_097_the_levels_add_no_light_at_any_height_and_width() {
    for height in [1, 2, 90, 270, 720, 1080, 1440, 2160, 4320] {
        for width in [-1.0, 0.0, 0.1, 1.0, 4.5, 7.3, 20.0, 100.0, 1e9] {
            let weights = level_weights(height, width);
            assert!(!weights.is_empty(), "{height} {width}");
            assert!(
                (sum(&weights) - 1.0).abs() < 1e-5,
                "{height} {width}: {weights:?}"
            );
            assert!(
                weights.iter().all(|w| *w >= 0.0),
                "{height} {width}: {weights:?}"
            );
            assert!(
                1u32 << (weights.len() - 1) <= height.max(2),
                "{height} {width}"
            );
        }
    }
}

// REQ-RND-097, criterion 1
#[test]
fn req_rnd_097_a_little_more_width_changes_the_weights_a_little() {
    let mut before = level_weights(1080, 1.0);
    let mut width = 1.0;
    while width < 30.0 {
        width *= 1.01;
        let now = level_weights(1080, width);
        for level in 0..now.len().max(before.len()) {
            let of = |weights: &[f32]| weights.get(level).copied().unwrap_or(0.0);
            assert!((of(&now) - of(&before)).abs() < 0.01, "{width}: {now:?}");
        }
        before = now;
    }
}

// REQ-RND-106, criterion 5
#[test]
fn req_rnd_106_the_border_is_a_part_of_the_height_and_none_at_an_edge_of_0() {
    let edge = BloomSettings::default().edge;
    let borders = [540, 720, 1080, 1440, 2160].map(|height| border(height, edge));
    assert_eq!(borders, [32, 32, 64, 96, 128]);
    for height in [0, 1, 20, 90, 1080, 4320] {
        for none in [0.0, -3.0, f32::NAN] {
            assert_eq!(border(height, none), 0, "{height} lines at {none}");
        }
        assert!(border(height, f32::INFINITY) <= height, "{height} lines");
    }
}

// The levels lie on the same pixels as without the border, so the glow in the middle is the same.
#[test]
fn req_rnd_106_the_border_is_a_whole_number_of_pixels_of_every_level() {
    for height in [135, 270, 540, 1080] {
        let (border, levels) = (border(height, 6.0), level_weights(height, 4.5).len());
        assert!(border > 0, "{height} lines");
        assert!(border.is_multiple_of(1 << levels), "{height}: {border}");
    }
}

/// The sides near which a pixel of the picture lies, as the shader has them.
fn sides_of_a_pixel(canvas: Canvas, (x, y): (f32, f32)) -> u32 {
    let (width, height) = (canvas.width as f32, canvas.height as f32);
    let inside = canvas.inside() as f32;
    let near = [x, width - x, height - y, y].map(|away| away < inside);
    (0..4)
        .filter(|side| near[*side])
        .map(|side| 1 << side)
        .sum()
}

/// Points all around a sphere.
fn around(middle: Vec3, radius: f32) -> impl Iterator<Item = Vec3> {
    let turn = |i: u8| f32::from(i) * std::f32::consts::TAU / 16.0;
    let points = (0..=8).flat_map(move |up| (0..16).map(move |along| (turn(up), turn(along))));
    points.map(move |(up, along)| {
        let ring = Vec3::new(along.cos(), 0.0, along.sin()) * up.sin();
        middle + (ring + Vec3::Y * up.cos()) * radius
    })
}

/// A camera that looks somewhere, with its band.
struct Seen {
    canvas: Canvas,
    view_proj: Mat4,
    band: Band,
}

impl Seen {
    /// A place at a part of the picture, from -1 to 1 across and up, and at a distance.
    fn place(&self, across: f32, up: f32, distance: f32) -> Vec3 {
        let back = self.view_proj.inverse();
        let [near, far] = [0.0, 1.0].map(|z| back.project_point3(Vec3::new(across, up, z)));
        near + (far - near).normalize() * distance
    }

    /// Whether a lamp that is a little larger would be at one side more. Only then can one be missed.
    fn is_almost_at_another_side(&self, middle: Vec3, radius: f32) -> bool {
        let larger = radius + 8.0 * self.band.pixel(middle);
        self.band.sides(middle, larger) != self.band.sides(middle, radius)
    }

    /// How many of the places around a drawn lamp read the small picture. Each has to be at a side
    /// that this lamp gives.
    fn reads(&self, middle: Vec3, radius: f32) -> usize {
        let sides = self.band.sides(middle, radius);
        assert_ne!(sides, 0, "a lamp in the band has a side");
        let pixels = around(middle, radius).map(|point| {
            let seen = self.view_proj.project_point3(point);
            let half = [self.canvas.width, self.canvas.height].map(|size| size as f32 / 2.0);
            ((seen.x + 1.0) * half[0], (1.0 - seen.y) * half[1])
        });
        // The filter reads up to two pixels away, and the picture there has pixels of two.
        let away = [(0.0, 0.0), (-5.0, 0.0), (5.0, 0.0), (0.0, -5.0), (0.0, 5.0)];
        let places = pixels.flat_map(|(x, y)| away.map(|(right, down)| (x + right, y + down)));
        let near = places.map(|place| sides_of_a_pixel(self.canvas, place));
        let near = near.filter(|near| *near != 0);
        near.inspect(|near| assert_ne!(near & sides, 0, "{middle} {radius}: {near:b} {sides:b}"))
            .count()
    }
}

// Bloom reads the small picture only at the sides that have a lamp. A side that is missed is a
// glow that is missed, so each pixel that can read a part of a drawn lamp has to be at one.
#[test]
fn req_rnd_106_no_lamp_of_the_small_picture_is_missed_at_a_side() {
    use glam::camera::rh::proj::directx;
    let canvas = Canvas {
        width: 960,
        height: 540,
        border: border(540, 6.0),
    };
    let view = Mat4::from_rotation_y(0.7) * Mat4::from_translation(Vec3::new(-3.0, -1.0, 2.0));
    let eye = view.inverse().transform_point3(Vec3::ZERO);
    let flat = directx::orthographic(-16.0, 16.0, -9.0, 9.0, 0.1, 500.0);
    let deep = directx::perspective(1.0, 16.0 / 9.0, 0.1, 500.0);
    // Places all over the wide picture and a little past it, for bodies of three sizes.
    let part = |i: i32, all: i32| i as f32 / (all - 1) as f32 * 2.6 - 1.3;
    let places = (0..150).flat_map(|up| (0..200).map(move |across| (across, up)));
    let lamps = places.flat_map(|at| [0.001, 0.03, 0.3].map(|size| (at, size)));
    let mut read = 0;
    for (projection, distance) in [(deep, 2.0), (deep, 20.0), (deep, 200.0), (flat, 20.0)] {
        let seen = Seen {
            canvas,
            view_proj: projection * view,
            band: Band::new(canvas, projection, view, eye),
        };
        let drawn = lamps.clone().map(|((across, up), size)| {
            let middle = seen.place(part(across, 200), part(up, 150), distance);
            (
                middle,
                (size * distance).max(LEAST_WIDTH / 2.0 * seen.band.pixel(middle)),
            )
        });
        let drawn = drawn.filter(|(middle, radius)| {
            seen.band.has(*middle, *radius) && seen.is_almost_at_another_side(*middle, *radius)
        });
        read += drawn
            .map(|(middle, radius)| seen.reads(middle, radius))
            .sum::<usize>();
    }
    assert!(read > 100_000, "the lamps reach the sides: {read}");
}

#[test]
fn a_scene_sets_the_strength_the_width_and_the_edge_and_leaves_the_threshold() {
    let game = BloomSettings {
        threshold: 0.5,
        ..BloomSettings::default()
    };
    let scene = SceneBloom {
        strength: 5.0,
        width: 9.0,
        edge: 3.0,
    };
    let both = game.in_scene(Some(scene));
    assert_eq!((both.strength, both.width, both.edge), (5.0, 9.0, 3.0));
    assert_eq!(both.threshold, 0.5);
    assert_eq!(game.in_scene(None), game);
    assert_eq!(
        BloomSettings::default().in_scene(Some(SceneBloom::default())),
        BloomSettings::default()
    );
}

#[test]
fn the_part_of_the_light_is_between_none_and_all() {
    let part = |strength| {
        BloomSettings {
            strength,
            ..BloomSettings::default()
        }
        .part()
    };
    assert_eq!(
        [part(-5.0), part(0.0), part(100.0), part(400.0)],
        [0.0, 0.0, 1.0, 1.0]
    );
}

// A small body asks whether another one hides it only when one is found here, so none may be missed.
#[test]
fn req_rnd_106_each_small_body_that_another_may_hide_is_found() {
    use super::beside::hidden::{rows_behind, Small};
    // Numbers from 0 to 1 without an order.
    let part = |i: usize, step: f32| ((i as f32 * step).sin() * 4_375.85).fract().abs();
    for (count, width) in [
        (0, 9.0),
        (1, 9.0),
        (2, 9.0),
        (700, 40.0),
        (700, 700.0),
        (700, 3_000.0),
    ] {
        let body = |i: usize| Small {
            row: 3 * i,
            place: Vec2::new(part(i, 12.989_8) - 0.5, part(i, 78.233)) * width,
            reach: 1.5 + 6.0 * part(i, 39.346),
            front: part(i, 11.135),
            is_long: i % 50 == 7,
        };
        // Some reach much farther than the others.
        let body = |i: usize| match body(i) {
            long if i % 20 == 3 => Small {
                reach: 60.0,
                is_long: i % 40 == 3,
                ..long
            },
            body => body,
        };
        let bodies: Vec<Small> = (0..count).map(body).collect();
        let reached = |a: &Small, b: &Small| a.place.distance(b.place) < a.reach + b.reach;
        let hidden =
            |a: &&Small| a.is_long || bodies.iter().any(|b| b.front < a.front && reached(a, b));
        let all: Vec<usize> = bodies.iter().filter(hidden).map(|body| body.row).collect();
        let found: Vec<usize> = rows_behind(&bodies).collect();
        assert_eq!(found, all, "{count} bodies in {width} pixels");
        assert!(count < 3 || !all.is_empty());
    }
}

// Only the narrow side of a thin body gets wider, whichever way it lies.
#[test]
fn req_rnd_106_a_thin_body_gets_wider_only_across() {
    use super::beside::wider::{Sight, Wider};
    let sight = |_| Sight {
        ahead: Vec3::NEG_Z,
        pixel: 0.01,
    };
    for degrees in [0.0, 30.0, 45.0, 90.0, 140.0_f32] {
        let long = Vec3::from(glam::Quat::from_rotation_z(degrees.to_radians()) * Vec3::Y);
        let thin = long.cross(Vec3::Z);
        let half_sides = [thin * 0.01, long * 2.0, Vec3::Z * 0.01];
        let wider = Wider::of(half_sides, 2.0, 0.05, sight);
        assert!(wider.narrow.dot(thin).abs() > 0.9999, "{degrees} degrees");
        assert!(
            (wider.times - Vec2::new(5.0, 1.0)).length() < 1e-3,
            "{wider:?}"
        );
    }
    let ball = Wider::of([Vec3::X, Vec3::Y, Vec3::Z], 1.0, 3.0, sight);
    assert!((ball.times - Vec2::splat(3.0)).length() < 1e-5, "{ball:?}");
    let large = Wider::of([Vec3::X, Vec3::Y, Vec3::Z], 1.0, 0.5, sight);
    assert!(!large.is_any());
}

// No point of a box is farther before another one than the bound, if the shader may read it there.
#[test]
fn req_rnd_106_no_point_of_a_body_hides_another_one_of_it() {
    use super::beside::wider::{deepest, Sight};
    let part = |i: usize, step: f32| ((i as f32 * step).sin() * 4_375.85).fract();
    let sight = Sight {
        ahead: Vec3::NEG_Z,
        pixel: 0.05,
    };
    let sizes = [
        Vec3::new(0.02, 0.02, 2.0),
        Vec3::new(0.02, 1.0, 2.0),
        Vec3::new(0.02, 0.3, 5.0),
        Vec3::new(0.1, 0.1, 0.4),
    ];
    let mut tightest = 0.0_f32;
    for (i, size) in (0..400).map(|i| (i, sizes[i % 4])) {
        let turned = [part(i, 12.989_8), part(i, 78.233), part(i, 39.346)].map(|part| part * 3.2);
        let turned = glam::Quat::from_euler(glam::EulerRot::XYZ, turned[0], turned[1], turned[2]);
        let half_sides = [Vec3::X, Vec3::Y, Vec3::Z].map(|side| turned * (side * size.dot(side)));
        let bound = deepest(half_sides, sight);
        for j in 0..4_000 {
            let n = 7 * (i * 4_000 + j);
            // From one point to the other. Half of the ways go mostly along the longest side.
            let less = if j % 2 == 0 { 1.0 } else { 0.05 };
            let way = half_sides[0] * 2.0 * part(n, 11.135)
                + half_sides[1] * 2.0 * less * part(n + 1, 11.135)
                + half_sides[2] * 2.0 * less * part(n + 2, 11.135);
            if way.x.abs().max(way.y.abs()) <= sight.pixel {
                assert!(-way.z <= bound, "{size}, {turned}: {way} and {bound}");
                tightest = tightest.max(-way.z / bound);
            }
        }
    }
    assert!(tightest > 0.5, "far too much: {tightest}");
}

// Each part of the small picture has a shader of its own out of several files. Without a GPU this
// tells which line is wrong.
#[test]
fn the_shaders_of_what_is_beside_the_picture_are_valid() {
    use wgpu::naga;
    let bodies = [
        shader_file!("texture_mapping.wgsl"),
        shader_file!("curvature.wgsl"),
        shader_file!("fog.wgsl"),
        shader_file!("glow_beside_seen.wgsl"),
        shader_file!("glow_beside_wide.wgsl"),
        shader_file!("level_change.wgsl"),
        shader_file!("glow_beside.wgsl"),
        shader_file!("clip_of_place.wgsl"),
    ];
    let sun = [
        shader_file!("fog.wgsl"),
        shader_file!("sun_disc.wgsl"),
        shader_file!("glow_beside_seen.wgsl"),
        shader_file!("glow_beside_wide.wgsl"),
        shader_file!("glow_beside_sun.wgsl"),
        shader_file!("clip_of_place.wgsl"),
    ];
    let sprites = [
        shader_file!("fog.wgsl"),
        shader_file!("sprite.wgsl"),
        shader_file!("clip_of_place.wgsl"),
        shader_file!("lit_air_none.wgsl"),
        shader_file!("glow_beside_seen.wgsl"),
        shader_file!("glow_beside_wide.wgsl"),
        shader_file!("sprite_glow.wgsl"),
    ];
    let over = [shader_file!("glow_beside_over.wgsl")];
    let smooth = [
        shader_file!("glow_beside_wide.wgsl"),
        shader_file!("glow_beside_smooth.wgsl"),
    ];
    for source in [
        bodies.concat(),
        sun.concat(),
        sprites.concat(),
        over.concat(),
        smooth.concat(),
    ] {
        let module = naga::front::wgsl::parse_str(&source);
        let module = module.unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        let flags = naga::valid::ValidationFlags::all();
        let valid =
            naga::valid::Validator::new(flags, naga::valid::Capabilities::all()).validate(&module);
        valid.unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    }
}
