//! A bronze lid 8 cm from a 0.5 mm source, with 49 actual star-shaped apertures.
use std::f32::consts::TAU;

use glam::{Mat4, Vec2, Vec3};
use vibe_assets::{AssetNames, Assets, MeshInModel, MeshPart, Model, ModelNode};
use vibe_core::ecs::Entity;
use vibe_core::Transform;
use vibe_renderer::rays::{RayPreference, RayShadowDenoiser};
use vibe_renderer::{Camera, Mesh, PointLight};

use super::Harness;

const PITCH: f32 = 0.012;
const LID_Z: f32 = -0.08;
pub(super) const CLOSED_RADIUS: f32 = 0.00025;
const RING: f32 = 0.0092;

fn center(index: usize) -> Vec2 {
    Vec2::new((index % 7) as f32 - 3.0, (index / 7) as f32 - 3.0) * PITCH
}

fn radius(index: usize) -> f32 {
    [0.00075, 0.001, 0.0014, 0.0019, 0.0026][index % 5] * 0.5
}

fn outline(index: usize) -> [Vec2; 10] {
    std::array::from_fn(|corner| {
        let angle = TAU * corner as f32 / 10.0 + TAU / 4.0;
        let distance = radius(index) * if corner % 2 == 0 { 1.0 } else { 0.55 };
        Vec2::new(angle.cos(), angle.sin()) * distance
    })
}

// A polygonal ring extends past its square cell's corners and stops short of every adjacent
// hole. Overlapping opaque triangles at cell borders leave no stray holes or cracks.
fn perforated_lid() -> Model {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for index in 0..49 {
        let base = positions.len() as u32;
        let middle = center(index);
        for point in outline(index) {
            positions.push((middle + point).extend(0.0).to_array());
            positions.push((middle + point.normalize() * RING).extend(0.0).to_array());
        }
        for corner in 0..10u32 {
            let inner = base + corner * 2;
            let next = base + (corner + 1) % 10 * 2;
            indices.extend([inner, inner + 1, next + 1, inner, next + 1, next]);
        }
    }
    Model {
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel {
            name: Some("Bronze star lid".into()),
            parts: vec![MeshPart {
                positions,
                normals: None,
                uvs: None,
                second_uvs: None,
                indices: Some(indices),
                material_index: None,
            }],
        }],
        materials: Vec::new(),
        textures: Vec::new(),
        picture_settings: Default::default(),
        level_sizes: Vec::new(),
        emissive_luminance: 1.0,
    }
}

pub(super) fn stage(h: &mut Harness, distance: f32) -> (Entity, Entity) {
    let height = distance * 1.05;
    h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -0.1),
        Camera::orthographic(height, 0.01, 100.0),
    ));
    h.cube(
        Vec3::new(0.0, 0.0, -distance - 0.05),
        Vec3::new(height * 2.0, height * 2.0, 0.1),
    );
    let lamp = h.light(Vec3::ZERO, CLOSED_RADIUS);
    let name = "test-lid.glb";
    let mut names = AssetNames::default();
    let id = names.handle::<Model>(name).id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, perforated_lid());
    h.world.insert_resource(names);
    h.world.insert_resource(models);
    let lid = h
        .world
        .spawn((Transform::from_xyz(0.0, 0.0, LID_Z), Mesh::asset(name)));
    h.draw();
    h.state.wait_for_copies();
    h.warm();
    (lamp, lid)
}

// All the outlines are the same star up to a scale and translation. Test against the ten
// triangles from the center to two successive boundary points.
fn inside(point: Vec2, star: &[Vec2; 10]) -> bool {
    (0..10).any(|i| {
        let a = star[i];
        let b = star[(i + 1) % 10];
        a.perp_dot(point) >= 0.0 && point.perp_dot(b) >= 0.0 && (b - a).perp_dot(point - a) >= 0.0
    })
}

/// Independent stratified apparent-disk reference. For this 0.25 mm sphere at metres of
/// distance, projected disk sampling differs negligibly from solid-angle sampling. Intersect
/// the exact star polygon in the lid plane; most screen pixels cannot reach any aperture.
pub(super) fn reference(size: (u32, u32), distance: f32) -> Vec<f32> {
    reference_at(size, distance, 0.0)
}

pub(super) fn reference_at(size: (u32, u32), distance: f32, movement: f32) -> Vec<f32> {
    let stars: [_; 49] = std::array::from_fn(outline);
    let aspect = size.0 as f32 / size.1 as f32;
    let height = distance * 1.05;
    let disk: [Vec2; 256] = std::array::from_fn(|index| {
        let angle = TAU * (index as u32).reverse_bits() as f32 / (u32::MAX as f32 + 1.0);
        Vec2::new(angle.cos(), angle.sin()) * ((index as f32 + 0.5) / 256.0).sqrt() * CLOSED_RADIUS
    });
    (0..size.1)
        .flat_map(|y| (0..size.0).map(move |x| (x, y)))
        .map(|(x, y)| {
            let receiver = Vec3::new(
                ((x as f32 + 0.5) / size.0 as f32 - 0.5) * height * aspect - movement,
                (0.5 - (y as f32 + 0.5) / size.1 as f32) * height,
                -distance,
            );
            let projection = receiver.truncate() * (-LID_Z / distance);
            let cell = (projection / PITCH).round();
            if cell.abs().max_element() > 3.0 {
                // The carried-lid comparison concerns the apertures, not the outside
                // edge of this finite test panel. The stationary view is within the grid.
                return f32::NAN;
            }
            let index = (cell.y as i32 + 3) as usize * 7 + (cell.x as i32 + 3) as usize;
            if (projection - center(index)).length() > radius(index) + CLOSED_RADIUS * 1.8 {
                return 0.0;
            }
            let axis = -receiver.normalize();
            let tangent = Vec3::Y.cross(axis).normalize();
            let bitangent = axis.cross(tangent);
            let lit = disk
                .iter()
                .filter(|sample| {
                    let emitter = tangent * sample.x + bitangent * sample.y;
                    let t = (LID_Z - receiver.z) / (emitter.z - receiver.z);
                    let at = receiver.lerp(emitter, t).truncate() - center(index);
                    inside(at, &stars[index])
                })
                .count();
            lit as f32 / disk.len() as f32
        })
        .collect()
}

pub(super) fn carry(h: &mut Harness, lamp: Entity, lid: Entity, frame: u32) -> f32 {
    let phase = frame % 48;
    let movement = (phase.min(48 - phase) as f32 - 12.0) * 0.025;
    h.world
        .get_mut::<Transform>(lamp)
        .expect("carried lamp")
        .position
        .x = movement;
    h.world
        .get_mut::<Transform>(lid)
        .expect("carried lid")
        .position
        .x = movement;
    movement
}

/// The peak and integral of the smallest star nearest the center of the grid.
pub(super) fn small_star(
    values: &[f32],
    size: (u32, u32),
    distance: f32,
    movement: f32,
) -> (f32, f32) {
    star_at(values, size, distance, movement, 25).expect("tracked star in view")
}

fn star_at(
    values: &[f32],
    size: (u32, u32),
    distance: f32,
    movement: f32,
    index: usize,
) -> Option<(f32, f32)> {
    let uv = center(index) / 0.084;
    let x =
        uv.x * size.1 as f32 + size.0 as f32 * 0.5 + movement / (distance * 1.05) * size.1 as f32;
    let y = (0.5 - uv.y) * size.1 as f32;
    let half = ((radius(index) + CLOSED_RADIUS * 2.0) / 0.084 * size.1 as f32 + 2.0).ceil() as i32;
    if x as i32 - half < 0
        || y as i32 - half < 0
        || x as i32 + half >= size.0 as i32
        || y as i32 + half >= size.1 as i32
    {
        return None;
    }
    let mut peak: f32 = 0.0;
    let mut energy = 0.0;
    for y in (y as i32 - half)..=(y as i32 + half) {
        for x in (x as i32 - half)..=(x as i32 + half) {
            let value = values[y as usize * size.0 as usize + x as usize];
            if !value.is_finite() {
                return None;
            }
            peak = peak.max(value);
            energy += value;
        }
    }
    Some((peak, energy))
}

pub(super) fn open(h: &mut Harness, lamp: Entity, lid: Entity) {
    h.world
        .get_mut::<PointLight>(lamp)
        .expect("opening lamp")
        .radius = 0.05;
    h.world
        .get_mut::<Transform>(lid)
        .expect("open lid")
        .position
        .x = 0.25;
}

/// Peak visibility in the projected area of each aperture, in the same order as the model.
pub(super) fn peaks(values: &[f32], size: (u32, u32)) -> [f32; 49] {
    std::array::from_fn(|index| {
        let uv = center(index) / 0.084;
        let xy = Vec2::new(
            uv.x * size.1 as f32 + size.0 as f32 * 0.5,
            (0.5 - uv.y) * size.1 as f32,
        );
        let half = (radius(index) / 0.084 * size.1 as f32 + 1.0).ceil() as i32;
        peak_in_box(values, size, xy, half)
    })
}

fn peak_in_box(values: &[f32], size: (u32, u32), xy: Vec2, half: i32) -> f32 {
    let mut peak: f32 = 0.0;
    for y in (xy.y as i32 - half)..=(xy.y as i32 + half) {
        for x in (xy.x as i32 - half)..=(xy.x as i32 + half) {
            if x >= 0 && y >= 0 && x < size.0 as i32 && y < size.1 as i32 {
                peak = peak.max(values[y as usize * size.0 as usize + x as usize]);
            }
        }
    }
    peak
}

#[test]
fn req_rnd_027_sized_lamp_closed_lid_keeps_apertures_and_opening_uses_new_radius() {
    let size = (384, 384);
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, RayShadowDenoiser::default())
    else {
        return;
    };
    let (lamp, lid) = stage(&mut h, 3.0);
    let mut average = vec![0.0; (size.0 * size.1) as usize];
    for _ in 0..16 {
        h.draw();
        for (sum, value) in average
            .iter_mut()
            .zip(h.visibility().expect("closed lid visibility"))
        {
            *sum += value / 16.0;
        }
    }
    let expected = peaks(&reference(size, 3.0), size);
    let actual = peaks(&average, size);
    for (index, (got, want)) in actual.into_iter().zip(expected).enumerate() {
        assert!(
            want > 0.3 && got > want * 0.55,
            "star {index}: {got} vs {want}"
        );
    }
    open(&mut h, lamp, lid);
    h.draw();
    let open = h.visibility().expect("open lid visibility");
    assert!(
        open.iter().all(|&value| value > 0.99),
        "history from the closed lid survived opening"
    );
}

#[test]
fn req_rnd_027_sized_lamp_carried_lid_keeps_the_smallest_stars() {
    let size = (768, 768);
    let Some(mut h) = Harness::new(size, RayPreference::Hardware, RayShadowDenoiser::default())
    else {
        return;
    };
    let (lamp, lid) = stage(&mut h, 3.0);
    carry(&mut h, lamp, lid, 0);
    h.warm();
    let mut energies: [Vec<f32>; 10] = Default::default();
    for frame in 0..24 {
        let movement = carry(&mut h, lamp, lid, frame);
        h.draw();
        let actual = h.visibility().expect("carried lid");
        let truth = reference_at(size, 3.0, movement);
        for (samples, index) in energies.iter_mut().zip((0..49).step_by(5)) {
            let measured = star_at(&actual, size, 3.0, movement, index);
            let expected = star_at(&truth, size, 3.0, movement, index);
            if let Some(((peak, energy), (want_peak, want_energy))) = measured.zip(expected) {
                assert!(
                    peak > want_peak * 0.45 && energy > want_energy * 0.65,
                    "star {index} dimmed in frame {frame}"
                );
                samples.push(energy / want_energy);
            }
        }
    }
    // The test also fails when the checks accidentally contain no visible reference star.
    let stable = energies.iter().filter(|samples| samples.len() >= 12);
    assert!(stable.clone().count() >= 5, "enough visible small stars");
    for samples in stable {
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        let sigma = (samples
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f32>()
            / samples.len() as f32)
            .sqrt();
        assert!(sigma < 0.12, "carried star flickers: {sigma}");
    }
}
