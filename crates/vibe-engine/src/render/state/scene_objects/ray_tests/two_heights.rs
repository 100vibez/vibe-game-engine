//! A mesh with water at one height and something else at another (REQ-RND-163, criterion 4).

use vibe_assets::{AssetReader, GltfLoader, Model};
use vibe_core::ecs::Entity;
use vibe_renderer::gi::TraceObject;

use super::*;

/// One mesh of two grids of 65 x 65 cells, more triangles than one piece of a mesh has. The
/// second one is 0.5 above the first, and is no water.
#[derive(Debug, Clone, Copy)]
struct Grids {
    /// Where each begins, and how wide both are.
    left: [f32; 2],
    width: f32,
    depth: f32,
    /// How far every other row of corners is above the rest.
    waves: f32,
}

const SMALL: Grids = Grids {
    left: [-4.0, 0.15],
    width: 3.85,
    depth: 4.0,
    waves: 0.0,
};

/// The nearest edges are 15 cm apart, and a corner of the simplified copy stands for more.
const LARGE: Grids = Grids {
    left: [-57.3, 0.6],
    width: 57.75,
    depth: 60.0,
    waves: 0.0,
};

impl Grids {
    fn file(self) -> Vec<u8> {
        const CELLS: u16 = 65;
        let (mut places, mut indices) = (Vec::new(), Vec::new());
        for (left, height) in self.left.into_iter().zip([0.0, 0.5]) {
            let first = places.len() as u16;
            let part = |cell: u16| f32::from(cell) / f32::from(CELLS);
            for place in 0..(CELLS + 1) * (CELLS + 1) {
                let (column, row) = (place % (CELLS + 1), place / (CELLS + 1));
                places.push([
                    left + self.width * part(column),
                    height + self.waves * f32::from(row % 2),
                    self.depth * (part(row) - 0.5),
                ]);
            }
            for cell in 0..CELLS * CELLS {
                let corner = first + cell / CELLS * (CELLS + 1) + cell % CELLS;
                let below = corner + CELLS + 1;
                indices.extend([corner, below, corner + 1, corner + 1, below, below + 1]);
            }
        }
        super::super::reload_tests::model_file(&places, &indices)
    }

    /// An entity with this mesh.
    fn spawn(self, world: &mut World, place: Transform) -> Entity {
        let mut names = AssetNames::default();
        let id = names.handle::<Model>("two.gltf").id();
        world.insert_resource(names);
        let reader = AssetReader::new(move |_: &std::path::Path| Ok(self.file()));
        let mut store = Assets::<Model>::default();
        let model = GltfLoader::load_with(&reader, "two.gltf").expect("a model");
        store.insert_with_id(id, model);
        world.insert_resource(store);
        world.spawn((place, Mesh::asset("two.gltf"), Material::default()))
    }
}

fn water_with_a_bed() -> (LevelWater, WaterDepth) {
    (LevelWater { ripples: 0. }, WaterDepth::default())
}

/// Draws until all rests: what has moved is in no bounced light for 30 frames. The rays of a lamp
/// are not looked at.
fn draw(state: &mut RenderState, world: &mut World) {
    for _ in 0..32 {
        frame(state, world, &[Ray::new(Vec3::Y, Vec3::NEG_Y, 0., 5.)]);
    }
}

/// The triangles of the grids that bounced light meets, in the space of the mesh. A cube beside
/// them has twelve triangles, with places of its own.
fn bounced(state: &RenderState) -> Vec<[Vec3; 3]> {
    let table = state.objects.read().expect("the table");
    let is_grid = |(part, _): &(&TraceObject, _)| part.mesh.triangles().len() > 12;
    let grids = table.trace_objects().filter(is_grid);
    grids
        .flat_map(|(part, _)| part.mesh.triangles().to_vec())
        .collect()
}

fn lowest(triangles: &[[Vec3; 3]]) -> f32 {
    let heights = triangles.iter().flatten().map(|corner| corner.y);
    heights.fold(f32::MAX, f32::min)
}

/// That these are the upper grid, all of it, and nothing else.
#[track_caller]
fn are_the_upper_grid(triangles: &[[Vec3; 3]], grids: Grids) {
    let lowest = lowest(triangles);
    // An average of many equal heights is rounded.
    assert!(lowest >= 0.5 - 1e-5, "a corner at {lowest}");
    let area = |[a, b, c]: &[Vec3; 3]| (*b - *a).cross(*c - *a).y.abs() / 2.0;
    let area: f32 = triangles.iter().map(area).sum();
    // The corners at the edge of the copy are averages too, so it is a little smaller.
    let whole = grids.width * grids.depth;
    assert!((0.95 * whole..=1.001 * whole).contains(&area), "{area}");
}

// The upper grid is no water, so it still stops the light of a lamp and bounces that of the scene.
#[test]
fn req_rnd_163_rays_meet_what_is_no_water_in_a_mesh_with_water() {
    let Some(mut state) = state() else {
        return;
    };
    let mut world = World::new();
    let water = SMALL.spawn(&mut world, Transform::default());
    let down = [-2.0, 2.0].map(|x| Ray::new(Vec3::new(x, 2., 0.13), Vec3::NEG_Y, 0., 5.));
    let mut seen = |world: &mut World| {
        let hits = frame(&mut state, world, &down);
        let found = [hits[0].found(), hits[1].found()];
        (
            found,
            lowest(&bounced(&state)),
            state.rays.stats().blas_builds,
        )
    };
    let (found, lowest, builds) = seen(&mut world);
    assert_eq!((found, lowest), ([true, true], 0.0));
    world.insert(water, water_with_a_bed());
    let with_water = seen(&mut world);
    assert_eq!(with_water, ([false, true], 0.5, builds + 1));
    // A table that is made again knows the rest of the mesh.
    world.spawn((
        Transform::from_xyz(20., 9., 0.),
        Mesh::cube(),
        Material::default(),
    ));
    assert_eq!(seen(&mut world), ([false, true], 0.5, builds + 2));
}

/// Two grids of this size, and how far apart they are.
fn grids_of(width: f32, gap: f32, waves: f32) -> Grids {
    Grids {
        left: [-width - gap / 2.0, gap / 2.0],
        width,
        depth: width,
        waves,
    }
}

/// Draws the grids with their origin moved by `origin`, at the same place in the world, scaled
/// in height by `scale`, and looks at what bounced light meets.
fn bounces_the_upper_grid(grids: Grids, origin: f32, scale: f32) -> bool {
    println!("{grids:?}, origin {origin}, scale {scale}");
    let Some(mut state) = state() else {
        return false;
    };
    let mut world = World::new();
    let moved = Grids {
        left: grids.left.map(|left| left - origin),
        ..grids
    };
    let place = Transform::from_xyz(origin, 0.0, 0.0);
    let water = moved.spawn(&mut world, place.with_scale(Vec3::new(1.0, scale, 1.0)));
    world.insert(water, water_with_a_bed());
    draw(&mut state, &mut world);
    are_the_upper_grid(&bounced(&state), grids);
    true
}

// The simplified copy joins corners that are near each other. None of them is of the water,
// whatever the size of the mesh, wherever it has its origin, and also when only the scale of the
// entity makes the water flat.
#[test]
fn req_rnd_163_bounced_light_meets_the_rest_and_no_water_at_every_size() {
    let sizes = [1.0, 4.0, 19.0, 57.75, 330.0, 1000.0];
    let shapes = [(0.0, 1.0), (0.0, 0.001), (0.1, 0.001)];
    let cases = sizes.map(|width| shapes.map(|shape| [0.0, 0.525].map(|at| (width, shape, at))));
    for &(width, (waves, scale), origin) in cases.iter().flatten().flatten() {
        let grids = grids_of(width, 0.0026 * width, waves);
        if !bounces_the_upper_grid(grids, origin, scale) {
            return;
        }
    }
    let wavy = |grids| Grids {
        waves: 0.1,
        ..grids
    };
    for (grids, scale) in [
        (SMALL, 1.0),
        (LARGE, 1.0),
        (wavy(SMALL), 0.001),
        (wavy(LARGE), 0.001),
    ] {
        bounces_the_upper_grid(grids, 0.0, scale);
    }
}

// Scaled almost flat, both grids are nearly at one height, but only the first is water. The same
// parts are water at both scales, so what was made for one is used for the other.
#[test]
fn req_rnd_163_bounced_light_meets_the_rest_of_a_mesh_at_every_scale() {
    let flat = Transform::from_scale(Vec3::new(1.0, 0.001, 1.0));
    for grids in [SMALL, LARGE] {
        let (Some(mut state), Some(mut fresh)) = (state(), state()) else {
            return;
        };
        let mut world = World::new();
        let water = grids.spawn(&mut world, flat);
        world.insert(water, water_with_a_bed());
        draw(&mut state, &mut world);
        are_the_upper_grid(&bounced(&state), grids);
        world.insert(water, Transform::default());
        draw(&mut state, &mut world);
        are_the_upper_grid(&bounced(&state), grids);
        // As in a scene that never had the other scale.
        draw(&mut fresh, &mut world);
        let same = bounced(&state) == bounced(&fresh);
        assert!(same, "the triangles of a fresh scene");
    }
}
