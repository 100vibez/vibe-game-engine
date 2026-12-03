//! Turns the entities of a frame into draw calls.

use std::sync::Arc;

use glam::Mat4;
use vibe_renderer::pass::DrawCall;
use vibe_renderer::{GpuMesh, Material, MeshSource, ModelUniformPbr};
use wgpu::util::DeviceExt;

use super::RenderState;
use crate::render::extraction::RenderableEntity;
use crate::render::model::{load_model_parts, ModelPart};

/// Which passes draw a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::render) enum SurfaceKind {
    Opaque,
    /// Solid with holes.
    Masked,
    /// Blended with what is behind it.
    Transparent,
}

impl From<&Material> for SurfaceKind {
    fn from(material: &Material) -> Self {
        if material.alpha_cutoff.is_some() {
            Self::Masked
        } else if material.base_color.w < 1.0 {
            Self::Transparent
        } else {
            Self::Opaque
        }
    }
}

impl RenderState {
    /// Creates the draw calls of all entities with a usable mesh.
    ///
    /// An entity with a material is one draw call. A model without one has a
    /// draw call for each material of its file.
    pub(super) fn create_draw_calls(&mut self, entities: &[RenderableEntity]) -> Vec<DrawCall> {
        let mut draw_calls = Vec::new();
        for entity in entities {
            match (&entity.material, &entity.mesh_source) {
                (Some(material), source) => {
                    if let Some(mesh) = self.mesh_cache.get(&self.context.device, source) {
                        let mut draw_call = self.create_draw_call(mesh, entity.transform, material);
                        draw_call.world_position = entity.transform.w_axis.truncate();
                        set_kind(&mut draw_call, material.into());
                        draw_calls.push(draw_call);
                    }
                }
                (None, MeshSource::Asset(path)) => {
                    for part in self.model_parts(path).iter() {
                        let mesh = part.mesh.clone();
                        let mut draw_call =
                            self.create_draw_call(mesh, entity.transform, &part.material);
                        // The parts share an origin, so they are sorted by their centres.
                        draw_call.world_position = entity.transform.transform_point3(part.center);
                        set_kind(&mut draw_call, part.kind);
                        draw_calls.push(draw_call);
                    }
                }
                (None, MeshSource::Primitive(_)) => {}
            }
        }
        draw_calls
    }

    /// Returns the parts of a model, which are loaded on first use. A model
    /// that cannot be loaded has no parts, and is reported once.
    fn model_parts(&mut self, path: &str) -> Arc<[ModelPart]> {
        if let Some(parts) = self.model_cache.get(path) {
            return Arc::clone(parts);
        }
        let (device, queue) = (&self.context.device, &self.context.queue);
        let parts: Arc<[ModelPart]> =
            match load_model_parts(device, queue, path, &mut self.texture_cache) {
                Ok(parts) => parts.into(),
                Err(err) => {
                    log::error!("Failed to load model '{path}': {err}");
                    Arc::new([])
                }
            };
        self.model_cache
            .insert(path.to_string(), Arc::clone(&parts));
        parts
    }

    fn create_draw_call(
        &mut self,
        mesh: GpuMesh,
        transform: Mat4,
        material: &Material,
    ) -> DrawCall {
        let model_uniform = ModelUniformPbr::from_material(transform, material);
        let model_buffer =
            self.context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Model Uniform Buffer"),
                    contents: bytemuck::bytes_of(&model_uniform),
                    usage: wgpu::BufferUsages::UNIFORM,
                });

        let mut draw_call = DrawCall::new(
            mesh.vertex_buffer,
            mesh.index_buffer,
            mesh.num_indices,
            Arc::new(model_buffer),
        );
        draw_call.material_bind_group = self.get_or_create_material_bind_group(material);
        draw_call
    }
}

fn set_kind(draw_call: &mut DrawCall, kind: SurfaceKind) {
    draw_call.is_masked = kind == SurfaceKind::Masked;
    draw_call.is_transparent = kind == SurfaceKind::Transparent;
}
