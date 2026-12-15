//! A volume of light probes around a room in a large scene: the light of the window falls off
//! from the window, and the sky does not leak in along the edges of a thin ceiling
//! (REQ-RND-073).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{AmbientLight, IndirectLight, ProbeVolume, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// Frames after which the probes of the grid and of the volume rest: 100 measurements of
/// each, 1024 in a frame.
const REST: u32 = 760;
/// The inside of the room: 10.6 × 3 × 10.6 m, its floor at 0.
const INSIDE: Vec3 = Vec3::new(10.6, 3.0, 10.6);
/// Thickness of the walls, and of the ceiling.
const WALL: f32 = 0.3;
const CEILING: f32 = 0.2;
/// The window in the front wall (at -Z): 2 m wide, from 0.8 m to 2.4 m above the floor.
const WINDOW: (f32, f32, f32) = (2.0, 0.8, 2.4);
/// The spacing of the volume.
pub(crate) const SPACING: f32 = 0.75;

/// What the room has.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    /// A window in the front wall.
    pub window: bool,
    /// A volume of probes around its inside.
    pub volume: bool,
    /// The albedo of its walls and its ceiling. The floor's is 0.6.
    pub walls: f32,
}

/// A room under an even sky, with a ceiling 20 cm thick and nothing above it, and walls 30 cm
/// thick, on a street of 40 × 40 m with a house 10 m high across it, as the demo's Room: the
/// scene's grid has its probes about 2 m apart.
pub(crate) fn room(eye: Vec3, target: Vec3, room: Room) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    scene.sun(sun_light().with_intensity(0.0));
    let grey = matte(0.6, 0.6, 0.6);
    let walls = matte(room.walls, room.walls, room.walls);
    let half = INSIDE * 0.5;
    let outer = INSIDE.x + 2.0 * WALL;
    let wall_x = half.x + WALL / 2.0;
    let middle = INSIDE.y / 2.0;
    for (place, size) in [
        (Vec3::new(17.75, -1.4, 0.0), Vec3::new(24.5, 0.4, 40.0)),
        (Vec3::new(18.0, 3.9, 0.0), Vec3::new(2.0, 10.2, 40.0)),
        (Vec3::new(0.0, -0.5, 0.0), Vec3::new(outer, 1.0, outer)),
    ] {
        scene.cube(place, size, grey.clone());
    }
    for (place, size) in [
        (
            Vec3::new(0.0, INSIDE.y + CEILING / 2.0, 0.0),
            Vec3::new(outer, CEILING, outer),
        ),
        (
            Vec3::new(-wall_x, middle, 0.0),
            Vec3::new(WALL, INSIDE.y, outer),
        ),
        (
            Vec3::new(wall_x, middle, 0.0),
            Vec3::new(WALL, INSIDE.y, outer),
        ),
        (
            Vec3::new(0.0, middle, wall_x),
            Vec3::new(INSIDE.x, INSIDE.y, WALL),
        ),
    ]
    .into_iter()
    .chain(front_wall(room.window))
    {
        scene.cube(place, size, walls.clone());
    }
    if room.volume {
        let around = ProbeVolume::new(INSIDE.x, INSIDE.y, INSIDE.z).with_spacing(SPACING);
        scene
            .doc
            .spawn("Room Probes")
            .position(0.0, middle, 0.0)
            .component("ProbeVolume", &around)
            .build();
    }
    scene
}

/// The pieces of the front wall, around the window or whole.
fn front_wall(window: bool) -> Vec<(Vec3, Vec3)> {
    let (half, z) = (INSIDE * 0.5, -(INSIDE.z + WALL) / 2.0);
    if !window {
        return vec![(
            Vec3::new(0.0, half.y, z),
            Vec3::new(INSIDE.x, INSIDE.y, WALL),
        )];
    }
    let (width, sill, head) = WINDOW;
    let side = (INSIDE.x - width) / 2.0;
    let side_x = f32::midpoint(width, side);
    vec![
        (
            Vec3::new(-side_x, half.y, z),
            Vec3::new(side, INSIDE.y, WALL),
        ),
        (
            Vec3::new(side_x, half.y, z),
            Vec3::new(side, INSIDE.y, WALL),
        ),
        (Vec3::new(0.0, sill / 2.0, z), Vec3::new(width, sill, WALL)),
        (
            Vec3::new(0.0, f32::midpoint(head, INSIDE.y), z),
            Vec3::new(width, INSIDE.y - head, WALL),
        ),
    ]
}

/// The light of the picture once the probes rest, as a part of the light of the sky, and
/// the picture, which is saved for review. Only the sky lights the scene. `None` without a
/// GPU.
pub(crate) fn rested(scene: &TestScene, name: &str) -> Option<Light> {
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    renderer.run(REST).expect("frames should render");
    let shot = scene.shoot_with(&mut renderer, &format!("probe_volumes_{name}"), 1);
    let hdr = renderer.render_hdr(1).expect("a frame should render");
    Some(Light { shot, hdr })
}

/// A picture and its light.
pub(crate) struct Light {
    pub shot: Shot,
    hdr: image::Rgba32FImage,
}

impl Light {
    /// The mean luminance of the pixels within `radius` of a world position.
    pub(crate) fn patch(&self, world: Vec3, radius: u32) -> f32 {
        let (x, y) = self.shot.pixel(world);
        let mut sum = 0.0;
        let mut count = 0.0;
        for py in y.saturating_sub(radius)..=y + radius {
            for px in x.saturating_sub(radius)..=x + radius {
                let p = self.hdr.get_pixel(px, py).0;
                sum += luma(Vec3::new(p[0], p[1], p[2]));
                count += 1.0;
            }
        }
        sum / count
    }
}

/// Distances from the front wall at which the floor is measured, in metres.
const ALONG: [f32; 8] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0];
/// Albedo of the floor.
const FLOOR: f32 = 0.6;
/// Albedo of the walls and the ceiling of the room of the window: so dark that the floor
/// gets almost only the sky that it sees through the window, which can be calculated.
const DARK: f32 = 0.02;

/// The light of the floor at `distance` from the window wall, below the middle of the
/// window, from the sky that it sees through the window: the integral of the cosines over
/// the opening, as far as the reveal of the wall lets a ray through, for a sky of radiance 1.
fn sky_through_the_window(distance: f32) -> f32 {
    const STEPS: usize = 200;
    let (width, sill, head) = WINDOW;
    let (dx, dy) = (width / STEPS as f32, (head - sill) / STEPS as f32);
    let beyond = (distance + WALL) / distance;
    let mut sum = 0.0;
    for i in 0..STEPS {
        let x = -width / 2.0 + (i as f32 + 0.5) * dx;
        for j in 0..STEPS {
            let y = sill + (j as f32 + 0.5) * dy;
            let through = (x * beyond).abs() <= width / 2.0 && y * beyond <= head;
            if through {
                let square = x * x + y * y + distance * distance;
                sum += y * distance / (square * square) * dx * dy;
            }
        }
    }
    FLOOR * sum / std::f32::consts::PI
}

/// The light of the floor in front of the window, from near it to far from it.
fn floor_from_window(volume: bool) -> Option<Vec<f32>> {
    let wall = -INSIDE.z / 2.0;
    let (eye, target) = (Vec3::new(0.0, 2.4, 3.5), Vec3::new(0.0, 0.0, -3.0));
    let walls = DARK;
    let scene = room(
        eye,
        target,
        Room {
            window: true,
            volume,
            walls,
        },
    );
    let shot = rested(&scene, &format!("window_{volume}"))?;
    let along = ALONG
        .iter()
        .map(|d| shot.patch(Vec3::new(0.0, 0.0, wall + d), 2));
    Some(along.collect())
}

/// How far the floor in front of the window may be from the calculated light, on average, as
/// a part of it. With the volume it is 0.185 on an Apple M5; with the grid alone 0.433. The
/// rest is the light of a probe above the floor: near the window it sees more of the window
/// than the floor does.
const WINDOW_ERROR: f32 = 0.25;

/// The mean of the differences of the light from the calculated light, each as a part of it.
fn mean_error(floor: &[f32]) -> f32 {
    let parts = ALONG.iter().zip(floor).map(|(distance, light)| {
        let expected = sky_through_the_window(*distance);
        (light - expected).abs() / expected
    });
    parts.sum::<f32>() / ALONG.len() as f32
}

// REQ-RND-073, criterion 5
#[test]
fn req_rnd_073_the_light_of_a_window_falls_off_from_the_window() {
    let with = require_gpu!(floor_from_window(true));
    let without = floor_from_window(false).expect("there is a GPU");
    let (error, grid_error) = (mean_error(&with), mean_error(&without));
    assert!(
        error < WINDOW_ERROR,
        "the floor differs from the light through the window by {error:.3}: {with:?}"
    );
    // The test can see the difference: the grid alone is far from it.
    assert!(grid_error > 2.0 * error, "{grid_error:.3}: {without:?}");
    // From 1 m on, the light falls off with every step away from the window.
    assert!(
        with[1..].windows(2).all(|pair| pair[1] < pair[0]),
        "{with:?}"
    );
}

/// The light along the cornice of the right wall, and of the middle of the ceiling, in a
/// closed room.
fn cornice(volume: bool) -> Option<(Vec<f32>, f32)> {
    let eye = Vec3::new(-2.0, 1.6, 1.0);
    let closed = Room {
        window: false,
        volume,
        walls: 0.6,
    };
    let scene = room(eye, Vec3::new(5.3, 2.9, -2.0), closed);
    let shot = rested(&scene, &format!("cornice_{volume}"))?;
    let corner = INSIDE * 0.5 - Vec3::splat(0.05);
    let along = (0..8).map(|i| {
        let z = -4.5 + i as f32;
        shot.patch(Vec3::new(corner.x, corner.y, z), 1)
    });
    let ceiling = shot.patch(Vec3::new(2.5, INSIDE.y, -2.0), 2);
    Some((along.collect(), ceiling))
}

/// The most light, as a part of the sky's, that the cornice and the ceiling of the closed
/// room may get. With the volume they get at most 5e-5 on an Apple M5; with the grid alone the
/// cornice gets 1.4e-3 to 2.2e-3, which shows as bright wedges under a sky far brighter than
/// the room.
const LEAK: f32 = 1e-4;

// REQ-RND-073, criterion 6
#[test]
fn req_rnd_073_no_sky_leaks_at_the_cornice_of_a_thin_ceiling() {
    let (cornice_with, ceiling_with) = require_gpu!(cornice(true));
    let (cornice_without, _) = cornice(false).expect("there is a GPU");
    let brightest = |line: &[f32]| line.iter().copied().fold(0.0, f32::max);
    let leak = brightest(&cornice_with).max(ceiling_with);
    assert!(
        leak < LEAK,
        "{leak} of the sky along the cornice: {cornice_with:?}"
    );
    // The test can see the leak: the grid alone lets it through.
    let grid_leak = brightest(&cornice_without);
    assert!(grid_leak > 10.0 * LEAK, "{grid_leak}: {cornice_without:?}");
}

/// The light of an open floor under the sky along a line across the border of a volume that
/// covers half of it, with probes, and the light of the sky alone in the middle.
fn across_the_border() -> Option<(Vec<f32>, f32)> {
    let mut scene = TestScene::new(Vec3::new(0.0, 5.0, 7.0), Vec3::new(0.0, 0.0, -1.0));
    scene.sun(sun_light().with_intensity(0.0));
    let floor = matte(FLOOR, FLOOR, FLOOR);
    scene.cube(Vec3::new(0.0, -0.1, 0.0), Vec3::new(40.0, 0.2, 40.0), floor);
    let half = ProbeVolume::new(6.0, 3.0, 12.0).with_spacing(SPACING);
    let place = scene.doc.spawn("Half").position(-3.0, 1.5, 0.0);
    place.component("ProbeVolume", &half).build();
    let probes = rested(&scene, "border")?;
    let line = (0..=32).map(|i| probes.patch(Vec3::new(-4.0 + i as f32 * 0.25, 0.0, 0.0), 1));
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = scene.renderer(&config).expect("there is a GPU");
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let sky = renderer.render_hdr(1).expect("a frame should render");
    let (x, y) = scene.pixel(Vec3::ZERO, WIDTH, HEIGHT);
    let p = sky.get_pixel(x, y).0;
    Some((line.collect(), luma(Vec3::new(p[0], p[1], p[2]))))
}

// REQ-RND-073, criterion 3
#[test]
fn req_rnd_073_an_open_floor_has_no_seam_where_a_volume_meets_the_grid() {
    let (line, sky) = require_gpu!(across_the_border());
    for light in &line {
        assert!(
            (light - sky).abs() < 0.03 * sky,
            "{light}, not {sky}: {line:?}"
        );
    }
    let step = line.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    let largest = step.fold(0.0, f32::max);
    assert!(largest < 0.002 * sky, "a step of {largest}: {line:?}");
}
