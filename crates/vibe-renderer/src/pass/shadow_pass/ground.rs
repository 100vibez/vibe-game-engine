//! The ground from a grid of heights in the maps of the sun (REQ-RND-161).

use std::sync::OnceLock;

use glam::Vec3;
use wgpu::{BindGroup, Device, Features, Queue, RenderPass, RenderPipeline};

use crate::csm::Cascade;
use crate::objects::Bounds;
use crate::shadow::{ShadowPipeline, SHADOW_DEPTH_FORMAT};
use crate::terrain::{pieces_of_ring, ring_across, TerrainFrame, TerrainView};

/// Draws the ground into a map. Its pipeline is made when a scene first has ground.
#[derive(Default)]
pub(super) struct Ground(OnceLock<RenderPipeline>);

impl Ground {
    /// Chooses the pieces that a map shows. They are of one spacing, whatever the place of
    /// the camera, so that a map stays right while the camera moves inside it.
    pub(super) fn choose(
        gpu: (&Device, &Queue),
        frame: &TerrainFrame,
        (layer, cascade): (usize, &Cascade),
    ) {
        let tiles = frame.on_gpu.tiles();
        let ring = ring_across(tiles, frame.detail, cascade.reach);
        let chosen = pieces_of_ring(tiles, frame.detail, ring, |low, high| {
            let bounds = Bounds::around([Vec3::from(low), Vec3::from(high)].into_iter());
            cascade.sees(bounds.center, bounds.radius)
        });
        let view = TerrainView::SunMap(layer);
        frame
            .on_gpu
            .set_view(gpu, view, (None, frame.detail), &chosen);
    }

    /// Draws the pieces that [`Ground::choose`] set for the map.
    pub(super) fn draw(
        &self,
        (device, shadows): (&Device, &ShadowPipeline),
        pass: &mut RenderPass<'_>,
        (frame, layer): (&TerrainFrame, usize),
        light: &BindGroup,
    ) {
        let pipeline = self.0.get_or_init(|| {
            // As the maps of the sun are drawn: see `ShadowPipeline::for_sun`.
            let unclipped = device.features().contains(Features::DEPTH_CLIP_CONTROL);
            let layout = shadows.light_layout();
            let depth = (unclipped, false);
            crate::terrain::shadow_pipeline(device, layout, SHADOW_DEPTH_FORMAT, depth)
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, light, &[]);
        frame.on_gpu.draw(pass, 1, TerrainView::SunMap(layer));
    }
}

/// The boxes of the tiles of the ground, for the place and the reach of the maps.
pub(super) fn boxes(frame: Option<&TerrainFrame>) -> Vec<Bounds> {
    let tiles = frame.map(|frame| frame.on_gpu.tiles());
    let boxes = tiles.into_iter().flat_map(|tiles| tiles.boxes());
    boxes
        .map(|(low, high)| Bounds::around([Vec3::from(low), Vec3::from(high)].into_iter()))
        .collect()
}
