//! The floor of a new scene of the editor under the light of probes: even, and without a dark
//! band at the foot of what stands on it (REQ-RND-069).

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AerialPerspective, IndirectLight, Material, Occlusion, QualityTier, RenderConfig,
};

use crate::common::*;
use crate::daylight::{config, sun, sunny_scene};
use crate::light_around_air::settle;
use crate::probe_grid::SUN_DIRECTION;

mod path_traced;

/// Frames after which every probe has been measured about 25 times.
const FRAMES: u32 = 100;
/// The pillar: 4 × 6 × 4 m, standing on the floor at the origin.
const PILLAR: Vec3 = Vec3::new(4.0, 6.0, 4.0);
/// Heights above the floor at which the foot of the pillar is compared with its middle.
const FOOT: [f32; 5] = [0.03, 0.06, 0.1, 0.15, 0.2];
/// The height of the pillar's side to which its foot is compared.
const MIDDLE: f32 = 0.6;
/// How far the light at the foot of the pillar may be from the path traced one, as a part of it.
const FOOT_ERROR: f32 = 0.25;
/// The brightness of the even sky over the foot of the pillar, as in the path traced picture.
const EVEN_SKY: f32 = 5000.0;
/// How much the open floor may vary, in steps of the 8-bit picture.
const FLOOR_STEPS: f32 = 1.0;

/// The floor of a new scene of the editor, a slab of 2000 × 0.1 × 2000 m with its top at 0
/// and an albedo of 0.3, with the pillar on it, in the sun and under the sky.
fn floor_with_pillar(eye: Vec3, target: Vec3) -> TestScene {
    let mut scene = sunny_scene(eye, target);
    scene.sun(sun(-SUN_DIRECTION, Vec3::ONE));
    let matt = |albedo: f32| Material {
        roughness: 1.0,
        ..matte(albedo, albedo, albedo)
    };
    let floor = Vec3::new(2000.0, 0.1, 2000.0);
    scene.cube(Vec3::new(0.0, -0.05, 0.0), floor, matt(0.3));
    scene.cube(Vec3::Y * PILLAR.y / 2.0, PILLAR, matt(0.6));
    scene
}

/// The light of the probes, or that of the sky alone, with the ambient occlusion of the demo.
fn with_probes(probes: bool) -> RenderConfig {
    let mut config = config();
    config.aerial_perspective = AerialPerspective::None;
    config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
    if probes {
        config.indirect_light = IndirectLight::Probes;
    }
    config
}

/// A picture with the light of the probes, or with that of the sky alone.
fn shot(scene: &TestScene, name: &str, probes: bool) -> Option<Shot> {
    let mut renderer: HeadlessRenderer = scene.renderer(&with_probes(probes))?;
    let name = format!("thin_floor_{name}_{probes}");
    Some(scene.shoot_with(&mut renderer, &name, FRAMES))
}

/// Whether a place on the floor is in the open: at least `margin` from the pillar and from
/// the box that its shadow falls in.
fn in_the_open(x: f32, z: f32, margin: f32) -> bool {
    let half = PILLAR / 2.0;
    let reach = PILLAR.y / -SUN_DIRECTION.y;
    let (dx, dz) = (SUN_DIRECTION.x * reach, SUN_DIRECTION.z * reach);
    let low_x = (-half.x).min(-half.x + dx) - margin;
    let high_x = half.x.max(half.x + dx) + margin;
    let low_z = (-half.z).min(-half.z + dz) - margin;
    let high_z = half.z.max(half.z + dz) + margin;
    !(low_x < x && x < high_x && low_z < z && z < high_z)
}

/// Whether the pillar hides a place on the floor from `eye`.
fn hidden(eye: Vec3, place: Vec3) -> bool {
    let (low, high) = (
        -PILLAR / 2.0 * Vec3::new(1.0, 0.0, 1.0),
        PILLAR / 2.0 * Vec3::new(1.0, 2.0, 1.0),
    );
    let way = place - eye;
    let (a, b) = ((low - eye) / way, (high - eye) / way);
    let enter = a.min(b).max_element();
    let leave = a.max(b).min_element();
    enter <= leave && leave > 0.0 && enter < 1.0
}

/// The 8-bit luminance of a place on the floor, averaged over four pixels, if the picture shows
/// it.
fn floor_luma(shot: &Shot, eye: Vec3, place: Vec3) -> Option<f32> {
    if hidden(eye, place) {
        return None;
    }
    let (x, y) = shot.pixel_inside(place)?;
    let pixels = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
        let p = shot.image.get_pixel(x + dx, y + dy).0;
        luma(Vec3::new(f32::from(p[0]), f32::from(p[1]), f32::from(p[2])))
    });
    Some(pixels.iter().sum::<f32>() / 4.0)
}

/// How far the 8-bit luminance of the open floor departs from a smooth surface, at most:
/// the floor is sampled every 0.5 m within `area` (x and z from, to) where the picture shows
/// it, and a quadratic in x and z is fitted to it, which takes in the slow change of the
/// light with the distance from the pillar and with the angle of view.
fn unevenness(shot: &Shot, eye: Vec3, area: [f32; 4], margin: f32) -> f32 {
    let [x0, x1, z0, z1] = area;
    let places = (0..=((x1 - x0) * 2.0) as u32).flat_map(|i| {
        (0..=((z1 - z0) * 2.0) as u32).map(move |j| (x0 + 0.5 * i as f32, z0 + 0.5 * j as f32))
    });
    let samples: Vec<_> = places
        .filter(|&(x, z)| in_the_open(x, z, margin))
        .filter_map(|(x, z)| Some((x, z, floor_luma(shot, eye, Vec3::new(x, 0.0, z))?)))
        .collect();
    assert!(
        samples.len() > 50,
        "too few places of open floor: {}",
        samples.len()
    );
    let fit = quadratic_fit(&samples);
    samples
        .iter()
        .map(|&(x, z, value)| (value - fit(x, z)).abs())
        .fold(0.0, f32::max)
}

/// The quadratic in x and z that is closest to the samples, by least squares.
fn quadratic_fit(samples: &[(f32, f32, f32)]) -> impl Fn(f32, f32) -> f32 {
    let terms = |x: f64, z: f64| [1.0, x, z, x * x, x * z, z * z];
    let mut normal = [[0.0f64; 7]; 6];
    for &(x, z, value) in samples {
        let t = terms(f64::from(x), f64::from(z));
        for (row, a) in t.iter().enumerate() {
            for (column, b) in t.iter().enumerate() {
                normal[row][column] += a * b;
            }
            normal[row][6] += a * f64::from(value);
        }
    }
    let coefficients = solve(normal);
    move |x, z| {
        let t = terms(f64::from(x), f64::from(z));
        t.iter().zip(coefficients).map(|(a, c)| a * c).sum::<f64>() as f32
    }
}

/// Solves six linear equations, given as rows with the right side last (Gauss-Jordan).
fn solve(mut rows: [[f64; 7]; 6]) -> [f64; 6] {
    for column in 0..6 {
        let pivot = (column..6)
            .max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs()))
            .expect("rows are left");
        rows.swap(column, pivot);
        let lead = rows[column][column];
        for value in &mut rows[column] {
            *value /= lead;
        }
        let lead_row = rows[column];
        for (_, row) in rows
            .iter_mut()
            .enumerate()
            .filter(|(row, _)| *row != column)
        {
            let factor = row[column];
            row.iter_mut()
                .zip(lead_row)
                .for_each(|(value, lead)| *value -= factor * lead);
        }
    }
    std::array::from_fn(|row| rows[row][6])
}

/// The light of the shaded side of the pillar near the floor, seen from close by, against the path
/// traced one: the least and the most over all places along the side and all heights of [`FOOT`],
/// each as a part of the light at [`MIDDLE`].
fn foot_against_path_traced() -> Option<[f32; 2]> {
    let scene = floor_with_pillar(Vec3::new(2.0, 1.0, 6.0), Vec3::new(0.0, 0.4, 2.0));
    let mut config = with_probes(true);
    config.debug.uniform_sky = Some(EVEN_SKY);
    let mut renderer = scene.renderer(&config)?;
    settle(&mut renderer, (WIDTH, HEIGHT));
    let shot = scene.shoot_with(&mut renderer, "thin_floor_foot", 1);
    let light = renderer.render_hdr(1).expect("a frame should render");
    let side = PILLAR.z / 2.0 + 0.01;
    let at = |place: usize, height: f32| {
        let x = -1.5 + 0.25 * place as f32;
        let (x, y) = shot.pixel(Vec3::new(x, height, side));
        let near = (x - 1..=x + 1).map(|x| light.get_pixel(x, y).0[1]);
        near.sum::<f32>()
    };
    let mut range = [f32::INFINITY, 0.0];
    for (height, shares) in FOOT.into_iter().zip(path_traced::SHARES) {
        for (place, share) in shares.into_iter().enumerate() {
            let part = at(place, height) / at(place, MIDDLE) / share;
            range = [range[0].min(part), range[1].max(part)];
        }
    }
    Some(range)
}

/// The unevenness of the open floor seen from the ground and from 60 m above, with the probes
/// and with the sky alone. Seen from above, more of the floor is in the light that bounces
/// from the pillar, so the open floor begins further from it.
fn floor_unevenness() -> [f32; 4] {
    let views = [
        (
            Vec3::new(8.0, 1.7, 14.0),
            Vec3::new(0.0, 0.0, 2.0),
            "ground",
            6.0,
        ),
        (
            Vec3::new(1.0, 60.0, 4.0),
            Vec3::new(1.0, 0.0, 1.0),
            "above",
            8.0,
        ),
    ];
    let areas = [[-6.0, 14.0, -4.0, 13.0], [-22.0, 22.0, -14.0, 18.0]];
    let mut floor = [0.0; 4];
    for (i, ((eye, target, name, margin), area)) in views.into_iter().zip(areas).enumerate() {
        let scene = floor_with_pillar(eye, target);
        for (k, probes) in [true, false].into_iter().enumerate() {
            let picture = shot(&scene, name, probes).expect("there is a GPU");
            floor[2 * i + k] = unevenness(&picture, eye, area, margin);
        }
    }
    floor
}

// REQ-RND-069, criteria 1 and 2
#[test]
fn req_rnd_069_a_thin_floor_is_even_and_the_foot_of_a_pillar_has_no_band() {
    let foot = require_gpu!(foot_against_path_traced());
    let floor = floor_unevenness();
    let seen = format!(
        "the foot has {:.3} to {:.3} of the path traced light; the floor varies by {:.2} steps \
         from the ground and {:.2} from above, {:.2} and {:.2} with the sky alone",
        foot[0], foot[1], floor[0], floor[2], floor[1], floor[3]
    );
    println!("{seen}");
    let right = foot.iter().all(|part| (part - 1.0).abs() < FOOT_ERROR);
    assert!(right, "{seen}");
    assert!(floor[0] < FLOOR_STEPS && floor[2] < FLOOR_STEPS, "{seen}");
}
