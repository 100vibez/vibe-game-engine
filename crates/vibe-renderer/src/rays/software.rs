//! The existing software BVH applied to the indexed scene. The tree is built once, in world
//! space. Its leaves keep the instance and original primitive IDs through BVH reordering.

use glam::Vec3;
use wgpu::{Buffer, BufferUsages, Device};

use super::{geometry::storage, RayError, RayInstance};
use crate::{
    gi::{Bvh, BvhNode, TraceTriangle},
    MeshData,
};

pub(super) struct SoftwareScene {
    pub nodes: Buffer,
    pub triangles: Buffer,
}

impl SoftwareScene {
    pub fn new(
        device: &Device,
        meshes: &[MeshData],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        let count = instances
            .iter()
            .try_fold(0usize, |total, i| {
                total.checked_add(meshes[i.mesh].indices.len() / 3)
            })
            .ok_or_else(|| RayError::Limit("software triangle count".into()))?;
        super::geometry::check_size(
            device,
            "software triangles",
            count as u64 * size_of::<TraceTriangle>() as u64,
        )?;
        let triangles = instances
            .iter()
            .enumerate()
            .flat_map(|(id, instance)| triangles_for(&meshes[instance.mesh], instance, id as u32))
            .collect();
        let mut bvh = Bvh::new(triangles);
        if bvh.nodes.is_empty() {
            bvh.nodes.push(BvhNode {
                min: [0.0; 3],
                max: [0.0; 3],
                first: u32::MAX,
                count: 0,
            });
        }
        Ok(Self {
            nodes: storage(device, "Ray BVH nodes", &bvh.nodes, BufferUsages::empty())?,
            triangles: storage(
                device,
                "Ray BVH triangles",
                &bvh.triangles,
                BufferUsages::empty(),
            )?,
        })
    }
}

fn triangles_for<'a>(
    mesh: &'a MeshData,
    instance: &'a RayInstance,
    id: u32,
) -> impl Iterator<Item = TraceTriangle> + 'a {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .map(move |(primitive, indices)| {
            let corners = [indices[0], indices[1], indices[2]].map(|i| {
                instance
                    .transform
                    .transform_point3(Vec3::from_array(mesh.vertices[i as usize].position))
            });
            let mut triangle = TraceTriangle::new(corners, Vec3::ZERO, Vec3::ZERO);
            triangle.instance = id;
            triangle.primitive = primitive as u32;
            triangle
        })
}
