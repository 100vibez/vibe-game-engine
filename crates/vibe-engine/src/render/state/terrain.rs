//! The terrain of the scene on the GPU (REQ-RND-161).

use std::sync::Arc;

use vibe_renderer::terrain::{
    pieces, Detail, TerrainData, TerrainFrame, TerrainOnGpu, TerrainView,
};
use vibe_renderer::Frustum;

use super::super::extraction::CameraData;

/// The terrain that was sent to the GPU, with the data that it was made of. `None` in
/// place of the terrain: the GPU did not take it, and it is not sent again.
#[derive(Default)]
pub(super) struct SceneTerrain {
    of: Option<(Arc<TerrainData>, Option<Arc<TerrainOnGpu>>)>,
    /// What the last frame drew of it.
    last: Option<TerrainFrame>,
}

impl SceneTerrain {
    /// The terrain as the last frame drew it.
    pub(super) fn last(&self) -> Option<&TerrainFrame> {
        self.last.as_ref()
    }

    /// The terrain of this frame with the pieces that the camera sees, if the scene has
    /// one. It is sent to the GPU when the scene has another than in the frame before.
    pub(super) fn frame(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        data: Option<&Arc<TerrainData>>,
        camera: &CameraData,
        detail: Detail,
    ) -> Option<TerrainFrame> {
        self.last = None;
        let Some(data) = data else {
            self.of = None;
            return None;
        };
        if !self
            .of
            .as_ref()
            .is_some_and(|(of, _)| Arc::ptr_eq(of, data))
        {
            let on_gpu = TerrainOnGpu::new(device, queue, data);
            let on_gpu = on_gpu.map_err(|reason| log::error!("The terrain is not drawn: {reason}"));
            self.of = Some((Arc::clone(data), on_gpu.ok().map(Arc::new)));
        }
        let on_gpu = self.of.as_ref()?.1.clone()?;
        let frustum = Frustum::from_view_proj(&(camera.projection * camera.view));
        let eye = [camera.position.x, camera.position.z];
        let seen = |low: [f32; 3], high: [f32; 3]| frustum.intersects_aabb(low.into(), high.into());
        let chosen = pieces(on_gpu.tiles(), detail, eye, seen);
        let view = (Some(eye), detail);
        on_gpu.set_view((device, queue), TerrainView::Camera, view, None, &chosen);
        self.last = Some(TerrainFrame {
            on_gpu,
            detail,
            eye,
        });
        self.last.clone()
    }
}

impl super::RenderState {
    /// How much memory of the GPU the maps of the terrain need that the last frame drew,
    /// in bytes.
    pub fn terrain_memory(&self) -> usize {
        let last = self.terrain.last();
        last.map_or(0, |frame| frame.on_gpu.bytes() as usize)
    }

    /// The terrain of this frame, if the scene has one.
    pub(super) fn terrain_frame(
        &mut self,
        scene: &super::super::extraction::ExtractedSceneData,
    ) -> Option<TerrainFrame> {
        let gpu = (&self.context.device, &self.context.queue);
        let Some(detail) = self.settings.config.terrain else {
            // The settings draw no ground: its maps leave the GPU.
            self.terrain = SceneTerrain::default();
            return None;
        };
        self.terrain
            .frame(gpu, scene.terrain.as_ref(), &scene.camera, detail)
    }
}
