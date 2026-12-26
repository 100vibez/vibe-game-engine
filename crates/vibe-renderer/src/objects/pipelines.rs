//! The pipelines that one pass draws its solid objects with.

use std::sync::OnceLock;

use wgpu::{RenderPipeline, ShaderModule};

use super::DrawObject;

/// What of an object chooses its pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawing {
    /// Whether the back of the triangles is visible.
    pub double_sided: bool,
    /// Whether its material hides the repeats of its maps (REQ-RND-085).
    pub hides_repeats: bool,
}

/// A pipeline for each [`Drawing`]. Those that hide repeats have a shader of their own, so that
/// other materials pay nothing for it, and are made when the first object needs them.
pub(crate) struct ObjectPipelines {
    single_sided: RenderPipeline,
    double_sided: RenderPipeline,
    hiding_repeats: [OnceLock<RenderPipeline>; 2],
}

impl ObjectPipelines {
    pub fn new(make: impl Fn(Drawing) -> RenderPipeline) -> Self {
        let ordinary = |double_sided| {
            make(Drawing {
                double_sided,
                hides_repeats: false,
            })
        };
        Self {
            single_sided: ordinary(false),
            double_sided: ordinary(true),
            hiding_repeats: Default::default(),
        }
    }

    /// The pipeline for an object. `make` is what [`Self::new`] was called with.
    pub fn choose(
        &self,
        object: &DrawObject,
        make: impl Fn(Drawing) -> RenderPipeline,
    ) -> &RenderPipeline {
        let double_sided = object.double_sided;
        if object.hides_repeats {
            return self.hiding_repeats[usize::from(double_sided)].get_or_init(|| {
                make(Drawing {
                    double_sided,
                    hides_repeats: true,
                })
            });
        }
        if double_sided {
            &self.double_sided
        } else {
            &self.single_sided
        }
    }
}

/// The shader of a pass for each way of reading the maps of a material, made when the first
/// pipeline needs it.
#[derive(Default)]
pub(crate) struct ObjectShaders([OnceLock<ShaderModule>; 2]);

impl ObjectShaders {
    pub fn get(&self, drawing: Drawing, make: impl FnOnce() -> ShaderModule) -> &ShaderModule {
        self.0[usize::from(drawing.hides_repeats)].get_or_init(make)
    }
}

#[cfg(test)]
mod tests;
