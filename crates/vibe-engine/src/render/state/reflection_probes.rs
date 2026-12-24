//! The reflection probes, which a pass of the render graph draws (ADR-0095), and the volumes
//! of light probes (ADR-0119).

use std::sync::Arc;

use vibe_renderer::{pass::PassResources, ProbeScene, VolumePlace};

use super::super::extraction::ExtractedSceneData;
use super::RenderState;

impl RenderState {
    /// The probes of this frame. With the first one, the frame is put together again with the
    /// pass that draws them and the surface shader that reads them, as it is when the scene
    /// gets or loses its water or asks for another bloom or grading.
    pub(super) fn prepare_reflections(
        &mut self,
        data: &ExtractedSceneData,
        passes: &mut PassResources,
    ) {
        self.elapsed_seconds += f64::from(passes.delta_time);
        passes.water = data.water.map(|mut body| {
            body.time.get_or_insert(self.elapsed_seconds as f32);
            body
        });
        let water_changed = self.features.set_water(data.water.is_some());
        let look_changed = self.features.set_scene_look((data.bloom, data.grade));
        let first_probe =
            !data.reflection_probes.is_empty() && self.features.draw_reflection_probes();
        if water_changed || look_changed || first_probe {
            self.rebuild_pipeline();
        }
        passes.reflection_probes = ProbeScene {
            places: Arc::from(data.reflection_probes.as_slice()),
            exposure: data.exposure,
            handovers: data.handovers,
        };
    }

    /// Hands the volumes of light probes to the frame, when they changed. With the first one,
    /// the frame is put together again with a surface shader that reads them.
    pub(super) fn probe_volumes(
        &mut self,
        data: &ExtractedSceneData,
        now: &mut Arc<[VolumePlace]>,
    ) {
        if !data.probe_volumes.is_empty() && self.features.read_probe_volumes() {
            self.rebuild_pipeline();
        }
        if **now != *data.probe_volumes {
            *now = Arc::from(data.probe_volumes.as_slice());
        }
    }
}
