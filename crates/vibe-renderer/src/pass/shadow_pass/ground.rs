//! The ground from a grid of heights in the maps of the sun (REQ-RND-161).

use std::sync::OnceLock;

use glam::{Vec2, Vec3};
use wgpu::{BindGroup, Device, Features, Queue, RenderPass, RenderPipeline};

use crate::csm::Cascade;
use crate::objects::Bounds;
use crate::shadow::{ShadowPipeline, SHADOW_DEPTH_FORMAT};
use crate::terrain::{pieces_of_ring, ring_across, Detail, TerrainFrame, TerrainView};

/// What a map shows of the ground: the terrain, by its address, the spacing of the pieces
/// that were chosen for the map, as their ring, the detail of the picture, which says where
/// the map has the ground deeper, and the eye of the picture that the map was drawn for.
/// `None` without ground.
pub(super) type Shown = Option<(usize, u32, Detail, [f32; 2])>;

/// What a map shows of the ground of a frame, or would show if it were drawn now.
pub(super) fn shown(frame: Option<&TerrainFrame>, cascade: &Cascade) -> Shown {
    let frame = frame?;
    let address = std::sync::Arc::as_ptr(&frame.on_gpu) as usize;
    Some((address, ring(frame, cascade), frame.detail, frame.eye))
}

/// Whether a map is still right for the ground of a frame: it shows the same terrain at the
/// same spacing for a picture of the same detail, and the eye is where the map allows it to be.
pub(super) fn is_right(kept: Shown, frame: Option<&TerrainFrame>, cascade: &Cascade) -> bool {
    match (kept, shown(frame, cascade)) {
        (Some((terrain, ring, detail, from)), Some((terrain_now, ring_now, detail_now, eye))) => {
            let gone = Vec2::from(from).distance(Vec2::from(eye));
            (terrain, ring, detail) == (terrain_now, ring_now, detail_now) && gone <= drift(cascade)
        }
        (kept, now) => kept.is_none() && now.is_none(),
    }
}

/// How far the eye may go from where it was when a map was drawn, in metres on the plan.
fn drift(cascade: &Cascade) -> f32 {
    super::FREE_MOVE * cascade.reach
}

/// The ring of the pieces that a map shows of a terrain.
fn ring(frame: &TerrainFrame, cascade: &Cascade) -> u32 {
    ring_across(frame.on_gpu.tiles(), frame.detail, cascade.reach)
}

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
        let chosen = pieces_of_ring(tiles, frame.detail, ring(frame, cascade), |low, high| {
            let bounds = Bounds::around([Vec3::from(low), Vec3::from(high)].into_iter());
            cascade.sees(bounds.center, bounds.radius)
        });
        let view = TerrainView::SunMap(layer);
        let picture = Some((frame.eye, drift(cascade)));
        frame
            .on_gpu
            .set_view(gpu, view, (None, frame.detail), picture, &chosen);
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
