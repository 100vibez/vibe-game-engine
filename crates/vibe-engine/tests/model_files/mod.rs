//! Models made in the tests of colliders made from models (REQ-PHYS-025 to REQ-PHYS-028),
//! and an app that loads them and runs physics. Each test program uses a part of them.
#![allow(dead_code)]

use std::time::Duration;

use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::core::{Clock, FixedTime};
use vibe_engine::ecs::Entity;
use vibe_engine::physics::advanced::rapier3d::prelude::{Collider as LibraryCollider, RigidBody};
use vibe_engine::prelude::*;

#[path = "../asset_files/mod.rs"]
mod asset_files;
pub use asset_files::{base64, Files};

/// A mesh of a model: its name, its points and its triangles.
pub struct MeshData {
    pub name: &'static str,
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// The data of a model file as it is put together: one buffer, and the views into it.
#[derive(Default)]
struct Parts {
    buffer: Vec<u8>,
    views: Vec<serde_json::Value>,
    accessors: Vec<serde_json::Value>,
}

impl Parts {
    /// Adds bytes as a view and an accessor, and returns the place of the accessor.
    fn add(&mut self, bytes: impl Iterator<Item = u8>, mut accessor: serde_json::Value) -> usize {
        let at = self.buffer.len();
        self.buffer.extend(bytes);
        let length = self.buffer.len() - at;
        let view = serde_json::json!({"buffer": 0, "byteOffset": at, "byteLength": length});
        self.views.push(view);
        accessor["bufferView"] = serde_json::json!(self.views.len() - 1);
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    /// Adds a mesh, and returns it as the file has it.
    fn mesh(&mut self, mesh: &MeshData) -> serde_json::Value {
        let (min, max) = bounds(&mesh.positions);
        let points = mesh
            .positions
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes());
        let positions = self.add(
            points,
            serde_json::json!({"componentType": 5126, "count": mesh.positions.len(),
                "type": "VEC3", "min": min, "max": max}),
        );
        let corners = mesh.indices.iter().flat_map(|i| i.to_le_bytes());
        let indices = self.add(
            corners,
            serde_json::json!({"componentType": 5125, "count": mesh.indices.len(),
                "type": "SCALAR"}),
        );
        serde_json::json!({"name": mesh.name,
            "primitives": [{"attributes": {"POSITION": positions}, "indices": indices}]})
    }
}

/// A model file (glTF, with its data in the file) with the meshes, and nodes that place a
/// mesh at a point.
pub fn model(meshes: &[MeshData], nodes: &[(usize, [f32; 3])]) -> Vec<u8> {
    let mut parts = Parts::default();
    let meshes: Vec<_> = meshes.iter().map(|mesh| parts.mesh(mesh)).collect();
    let nodes: Vec<_> = nodes
        .iter()
        .map(|(mesh, at)| serde_json::json!({"mesh": mesh, "translation": at}))
        .collect();
    let roots: Vec<usize> = (0..nodes.len()).collect();
    let uri = format!(
        "data:application/octet-stream;base64,{}",
        base64(&parts.buffer)
    );
    serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": parts.buffer.len(), "uri": uri}],
        "bufferViews": parts.views,
        "accessors": parts.accessors,
        "meshes": meshes,
        "nodes": nodes,
        "scenes": [{"nodes": roots}],
        "scene": 0,
    })
    .to_string()
    .into_bytes()
}

fn bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    for position in positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(position[axis]);
            max[axis] = max[axis].max(position[axis]);
        }
    }
    (min, max)
}

/// A flat square at the height `y`, `size` wide, centred on the origin, cut into `cuts` x
/// `cuts` squares of two triangles each, facing up.
pub fn grid(name: &'static str, size: f32, cuts: u32, y: f32) -> MeshData {
    let corners = cuts + 1;
    let step = size / cuts as f32;
    let mut positions = Vec::new();
    for row in 0..corners {
        for column in 0..corners {
            let x = -size / 2.0 + column as f32 * step;
            let z = -size / 2.0 + row as f32 * step;
            positions.push([x, y, z]);
        }
    }
    let mut indices = Vec::new();
    for row in 0..cuts {
        for column in 0..cuts {
            let corner = row * corners + column;
            let (right, below) = (corner + 1, corner + corners);
            indices.extend([corner, below, right, right, below, below + 1]);
        }
    }
    MeshData {
        name,
        positions,
        indices,
    }
}

/// A box with the half-extents, centred on the origin: 8 corners and 12 triangles.
pub fn cuboid(name: &'static str, half: [f32; 3]) -> MeshData {
    let [x, y, z] = half;
    let positions = vec![
        [-x, -y, -z],
        [x, -y, -z],
        [x, y, -z],
        [-x, y, -z],
        [-x, -y, z],
        [x, -y, z],
        [x, y, z],
        [-x, y, z],
    ];
    let indices = vec![
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7, 3,
        1, 2, 6, 1, 6, 5,
    ];
    MeshData {
        name,
        positions,
        indices,
    }
}

/// An app without a window whose frames are one fixed step long, with the files.
pub fn app(files: &Files) -> App {
    let step = FixedTime::default().step();
    Game::new()
        .resource(files.reader())
        .resource(Clock::with_frames_of(step))
        .into_app()
}

/// Runs frames until no file is read, no asset waits and no collider waits, and then two
/// more, so that physics has made the colliders.
pub fn settle(app: &mut App) {
    for _ in 0..5000 {
        app.update();
        let assets = app.world().resource::<AssetQueue>().is_idle();
        let colliders = app.world().resource::<ModelColliders>().is_idle();
        if assets && colliders {
            app.update();
            app.update();
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the colliders were not made");
}

/// Runs frames, one fixed step each.
pub fn steps(app: &mut App, count: u32) {
    for _ in 0..count {
        app.update();
    }
}

pub fn physics(app: &App) -> &PhysicsWorld {
    app.world().resource::<PhysicsWorld>()
}

/// The collider of an entity in the library, if it has one.
pub fn collider(app: &App, entity: Entity) -> Option<&LibraryCollider> {
    let physics = physics(app);
    let handle = physics.collider_handle(entity)?;
    physics.colliders().get(handle)
}

/// The body of an entity in the library.
pub fn body(app: &App, entity: Entity) -> &RigidBody {
    let physics = physics(app);
    let handle = physics.body_handle(entity).expect("the entity has a body");
    physics.bodies().get(handle).expect("the body exists")
}

/// The height at which a ray straight down from 10 m over `x, z` hits, and what it hits.
pub fn hit_from_above(app: &App, x: f32, z: f32) -> Option<(Entity, f32)> {
    let from = Vec3::new(x, 10.0, z);
    let hit = physics(app).ray_cast(from, Vec3::NEG_Y, 100.0, true)?;
    Some((hit.entity, hit.point.y))
}

pub fn transform(app: &App, entity: Entity) -> Transform {
    *app.world().get::<Transform>(entity).expect("a transform")
}
