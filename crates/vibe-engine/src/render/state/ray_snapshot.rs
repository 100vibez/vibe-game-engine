//! The exact ray scene follows the raster object table's accepted mesh pieces and rows.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[cfg(not(target_arch = "wasm32"))]
use glam::Mat4;
use vibe_core::ecs::Entity;
#[cfg(not(target_arch = "wasm32"))]
use vibe_renderer::rays::LAMP_SHADOW_MASK;
#[cfg(not(target_arch = "wasm32"))]
use vibe_renderer::rays::{CachedRasterCoverage, CachedRasterPiece, RasterRayCache};
use vibe_renderer::rays::{RasterInstanceKey, RasterRaySnapshot, RayBackend, RayLamp, RayScene};
use vibe_renderer::{objects::ObjectTable, pass::PassResources, LampUniform};
use vibe_renderer::{GpuMesh, Material, ModelUniformPbr, RenderConfig, RenderContext};

use crate::render::{extraction::CollectedLights, textures::RasterColorCoverage};

impl super::RenderState {
    pub(super) fn select_ray_lamp(
        &mut self,
        resources: &mut PassResources,
        lamps: &[LampUniform],
        lights: &CollectedLights,
    ) {
        if self.settings.config.ray_shadows.is_some() {
            resources.ray_lamp = RayLamp::first(lamps, &lights.lamp_entities);
        }
        self.rays.exclusions = resources
            .ray_lamp
            .and_then(|lamp| lights.exclusions.get(&lamp.entity()))
            .cloned();
    }
}

pub(super) struct RasterPiece {
    pub entity: Entity,
    pub piece: u32,
    pub row: u32,
    pub mesh: GpuMesh,
    pub material: Material,
    pub coverage: Option<RasterColorCoverage>,
}

impl RasterPiece {
    fn same_ray_data(&self, other: &Self) -> bool {
        let (a, b) = (&self.material, &other.material);
        self.entity == other.entity
            && self.piece == other.piece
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
    indices: Vec<usize>,
    keys: Vec<RasterInstanceKey>,
}

#[derive(Default)]
pub(super) struct RasterRays {
    /// Whether the current raster table was made with ray geometry enabled, even if a build failed.
    pub attempted: bool,
    topology: Option<Topology>,
    pieces: Vec<RasterPiece>,
    exclusions: Option<Arc<HashSet<Entity>>>,
    #[cfg(not(target_arch = "wasm32"))]
    cache: Option<RasterRayCache>,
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

    /// Update the ray cache from the accepted raster pieces. A pending BLAS never prevents
    /// a raster piece from appearing; ready pieces join the next ray snapshot independently.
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
            self.pieces.clear();
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.cache = None;
            }
            return;
        }
        let same = self.topology.is_some()
            && self.pieces.len() == pieces.len()
            && self
                .pieces
                .iter()
                .zip(&pieces)
                .all(|(a, b)| a.same_ray_data(b));
        self.pieces = pieces;
        if same {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.rebuild(context, |row| {
            Mat4::from_cols_array_2d(&rows[row as usize].model)
        });
        #[cfg(target_arch = "wasm32")]
        let _ = rows;
    }

    fn report_fallback(&mut self, reason: String) {
        if self.notice.as_ref() != Some(&reason) {
            log::info!("Sized-lamp shadows use regular shadow maps: {reason}");
            self.notice = Some(reason);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn rebuild(&mut self, context: &RenderContext, transform: impl Fn(u32) -> Mat4) {
        match self.build(context, transform) {
            Ok(topology) => {
                self.topology = Some(topology);
                self.notice = None;
            }
            Err(error) => {
                self.topology = None;
                self.cache = None;
                self.report_fallback(error.to_string());
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn build(
        &mut self,
        context: &RenderContext,
        transform: impl Fn(u32) -> Mat4,
    ) -> Result<Topology, vibe_renderer::rays::RayError> {
        let device = context
            .ray_device()
            .expect("checked device for ray snapshot");
        if self.cache.is_none() {
            self.cache = Some(RasterRayCache::new(device)?);
        }
        let inputs: Vec<_> = self
            .pieces
            .iter()
            .map(|piece| CachedRasterPiece {
                entity: piece.entity,
                piece: piece.piece,
                mesh: &piece.mesh,
                material: &piece.material,
                coverage: piece
                    .coverage
                    .as_ref()
                    .map(|coverage| CachedRasterCoverage {
                        view: &coverage.view,
                        size: coverage.size,
                        filter: coverage.filter,
                        edges: coverage.edges,
                    }),
                transform: transform(piece.row),
                mask: if self
                    .exclusions
                    .as_ref()
                    .is_some_and(|set| set.contains(&piece.entity))
                {
                    !LAMP_SHADOW_MASK
                } else {
                    u8::MAX
                },
            })
            .collect();
        let previous = self
            .topology
            .as_ref()
            .map(|topology| topology.scene.lock().expect("ray scene"));
        let result =
            self.cache
                .as_mut()
                .expect("ray cache")
                .update(device, &inputs, previous.as_deref())?;
        Ok(Topology {
            scene: Arc::new(Mutex::new(result.scene)),
            indices: result.pieces,
            keys: result.keys,
        })
    }

    /// Admit newly completed BLASes without rebuilding the raster table. Capture current
    /// transforms by the accepted raster rows of the matching pieces.
    pub fn frame(
        &mut self,
        context: &RenderContext,
        table: &ObjectTable,
    ) -> Option<RasterRaySnapshot> {
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .cache
            .as_mut()
            .is_some_and(|cache| cache.admission_ready(&context.device))
        {
            self.rebuild(context, |row| {
                table
                    .row_transform(row)
                    .expect("ray row belongs to raster table")
            });
        }
        #[cfg(target_arch = "wasm32")]
        let _ = context;
        self.snapshot(table)
    }

    pub fn snapshot(&self, table: &ObjectTable) -> Option<RasterRaySnapshot> {
        let topology = self.topology.as_ref()?;
        let transforms = topology
            .indices
            .iter()
            .map(|&index| {
                table
                    .row_transform(self.pieces[index].row)
                    .expect("ray row belongs to raster table")
            })
            .collect();
        Some(
            RasterRaySnapshot::new(
                Arc::clone(&topology.scene),
                transforms,
                topology.keys.clone(),
            )
            .with_lamp_exclusions(self.exclusions.clone()),
        )
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn admitted(&self, entity: Entity) -> bool {
        self.topology
            .as_ref()
            .is_some_and(|topology| topology.keys.iter().any(|key| key.entity == entity))
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn pending(&self) -> bool {
        self.cache.as_ref().is_some_and(RasterRayCache::pending)
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn stats(&self) -> vibe_renderer::rays::RayCacheStats {
        self.cache
            .as_ref()
            .map_or_else(Default::default, RasterRayCache::stats)
    }
}
