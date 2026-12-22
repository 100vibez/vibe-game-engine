//! The exact ray scene follows the raster object table's accepted mesh pieces and rows.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use glam::Mat4;
use vibe_core::ecs::Entity;
use vibe_renderer::objects::ObjectTable;
use vibe_renderer::rays::{RasterRaySnapshot, RayBackend, RayInstance, RayScene};
use vibe_renderer::{GpuMesh, Material, ModelUniformPbr, RenderConfig, RenderContext};

use crate::render::textures::RasterColorCoverage;

pub(super) struct RasterPiece {
    pub entity: Entity,
    pub row: u32,
    pub mesh: GpuMesh,
    pub material: Material,
    pub coverage: Option<RasterColorCoverage>,
}

impl RasterPiece {
    fn same_ray_data(&self, other: &Self) -> bool {
        let (a, b) = (&self.material, &other.material);
        self.entity == other.entity
            && Arc::ptr_eq(&self.mesh.vertex_buffer, &other.mesh.vertex_buffer)
            && Arc::ptr_eq(&self.mesh.index_buffer, &other.mesh.index_buffer)
            && a.base_color.w.to_bits() == b.base_color.w.to_bits()
            && a.alpha_cutoff.map(f32::to_bits) == b.alpha_cutoff.map(f32::to_bits)
            && a.uv_scale == b.uv_scale
            && a.texture_mapping == b.texture_mapping
            && (!a.alpha_cutoff.is_some_and(|cutoff| cutoff > 0.0)
                || self.coverage == other.coverage)
    }
}

struct Topology {
    scene: Arc<Mutex<RayScene>>,
    pieces: Vec<RasterPiece>,
}

#[derive(Default)]
pub(super) struct RasterRays {
    /// Whether the current raster table was made with ray geometry enabled, even if a build failed.
    pub attempted: bool,
    topology: Option<Topology>,
    notice: Option<String>,
}

impl RasterRays {
    pub fn wants(context: &RenderContext, config: &RenderConfig) -> bool {
        config.ray_shadows.is_some()
            && config.surface == vibe_renderer::Surface::Deferred
            && context
                .ray_device()
                .is_some_and(|device| device.backend() == RayBackend::Hardware)
    }

    pub fn note_request(&mut self, context: &RenderContext, config: &RenderConfig) {
        if config.ray_shadows.is_none() {
            self.notice = None;
            return;
        }
        if !Self::wants(context, config) {
            let reason = if config.surface != vibe_renderer::Surface::Deferred {
                "sized ray shadows require deferred lighting"
            } else if context.ray_device().is_some() {
                // The device selector already logged the particular missing capability.
                "the selected backend uses compute rather than ray queries"
            } else {
                "the render device was created without ray selection"
            };
            self.report_fallback(reason.into());
        }
    }

    /// Publish a ray topology only for the same accepted raster rows. The initial AS build and
    /// texture coverage pack finish before the raster table is replaced, so consumers cannot
    /// draw one topology with the other topology's visibility.
    pub fn replace(
        &mut self,
        context: &RenderContext,
        config: &RenderConfig,
        pieces: Vec<RasterPiece>,
        rows: &[ModelUniformPbr],
    ) {
        self.attempted = Self::wants(context, config);
        if !self.attempted {
            self.topology = None;
            return;
        }
        if let Some(topology) = &mut self.topology {
            if topology.pieces.len() == pieces.len()
                && topology
                    .pieces
                    .iter()
                    .zip(&pieces)
                    .all(|(a, b)| a.same_ray_data(b))
            {
                // The raster material/row may change without changing any ray input.
                topology.pieces = pieces;
                return;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        match self.build(context, pieces, rows) {
            Ok(topology) => {
                self.topology = Some(topology);
                self.notice = None;
            }
            Err(error) => {
                self.topology = None;
                self.report_fallback(error.to_string());
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (pieces, rows);
    }

    fn report_fallback(&mut self, reason: String) {
        if self.notice.as_ref() != Some(&reason) {
            log::info!("Sized-lamp shadows use regular shadow maps: {reason}");
            self.notice = Some(reason);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn build(
        &mut self,
        context: &RenderContext,
        pieces: Vec<RasterPiece>,
        rows: &[ModelUniformPbr],
    ) -> Result<Topology, vibe_renderer::rays::RayError> {
        use vibe_renderer::rays::{RasterCoverage, RasterRayMaterial};
        let device = context
            .ray_device()
            .expect("checked device for ray snapshot");
        let mut mesh_indices = HashMap::new();
        let mut meshes = Vec::new();
        let mut materials = Vec::with_capacity(pieces.len());
        let mut instances = Vec::with_capacity(pieces.len());
        for (index, piece) in pieces.iter().enumerate() {
            let key = (
                Arc::as_ptr(&piece.mesh.vertex_buffer),
                Arc::as_ptr(&piece.mesh.index_buffer),
            );
            let mesh = *mesh_indices.entry(key).or_insert_with(|| {
                let index = meshes.len();
                meshes.push(piece.mesh.clone());
                index
            });
            let coverage = piece.coverage.as_ref().map(|coverage| RasterCoverage {
                view: &coverage.view,
                size: coverage.size,
                filter: coverage.filter,
                edges: coverage.edges,
            });
            materials.push(RasterRayMaterial::new(&piece.material, coverage));
            let model = Mat4::from_cols_array_2d(&rows[piece.row as usize].model);
            instances.push(RayInstance::new(mesh, index, model));
        }
        let scene = RayScene::from_raster(device, &meshes, &materials, &instances)?;
        Ok(Topology {
            scene: Arc::new(Mutex::new(scene)),
            pieces,
        })
    }

    /// Capture the current raster transforms, including every rigid mover, together with the
    /// topology. The ray consumer updates the TLAS in the same submission as its queries.
    pub fn frame(&self, table: &ObjectTable) -> Option<RasterRaySnapshot> {
        let topology = self.topology.as_ref()?;
        let transforms = topology
            .pieces
            .iter()
            .map(|piece| {
                table
                    .row_transform(piece.row)
                    .expect("ray row belongs to raster table")
            })
            .collect();
        Some(RasterRaySnapshot::new(
            Arc::clone(&topology.scene),
            transforms,
        ))
    }
}
