//! The reflection probes, which a pass of the render graph draws (ADR-0095), and the volumes
//! of light probes (ADR-0119).

use std::sync::Arc;

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::pass::{EvenLight, PassResources};
use vibe_renderer::{ProbeScene, SceneLook, VolumePlace};

use super::super::extraction::ExtractedSceneData;
use super::RenderState;
use crate::render::textures::TextureId;

impl RenderState {
    /// The probes of this frame. With the first one, the frame is put together again with the
    /// pass that draws them and the surface shader that reads them, as it is when the scene
    /// gets or loses its water, asks for another look or shows its first clear coat.
    pub(super) fn prepare_reflections(
        &mut self,
        data: &ExtractedSceneData,
        passes: &mut PassResources,
    ) {
        self.over_time.elapsed_seconds += f64::from(passes.delta_time);
        // The water keeps the time that the world gave it, or none: the seconds that this
        // renderer counts are not a time of the world.
        passes.water.clone_from(&data.water);
        if let Some(depth) = passes.water.as_mut().and_then(|water| water.depth.as_mut()) {
            let map = data.water_map.as_ref().map(|map| TextureId::File(map.id));
            let map = map.and_then(|map| self.textures.view(map, TextureContent::Numbers));
            depth.map = map.cloned();
        }
        let water_changed = self.features.set_water(data.water.as_ref());
        let looks_changed = self.features.set_looks(data.lights.looks.is_some());
        let focus = &mut self.over_time.focus;
        let lens = focus.follow(data.lens.as_ref(), passes.delta_time);
        passes.lens = lens.map(|lens| lens.blur(&data.camera.projection));
        if let Some(smoothing) = data.smoothing {
            passes.settings.config.keep_thin_things = smoothing.keep_thin_things;
        }
        let seconds = self.over_time.elapsed_seconds;
        passes.film = data.film.map(|film| film.frame(seconds));
        let look_changed = self.features.set_scene_look(SceneLook {
            bloom: data.bloom,
            grade: data.grade,
            lens: lens.is_some(),
            film: data.film.map(|film| film.parts()).unwrap_or_default(),
        });
        let first_probe =
            !data.reflection_probes.is_empty() && self.features.draw_reflection_probes();
        let first_coat = self.known.coated && self.features.draw_coats();
        let first_thin = self.known.thin && self.features.draw_thin(&passes.settings.config);
        let first = first_probe || first_coat || first_thin;
        if water_changed || looks_changed || look_changed || first {
            self.rebuild_pipeline();
        }
        passes.reflection_probes = ProbeScene {
            places: Arc::from(data.reflection_probes.as_slice()),
            exposure: data.exposure,
            handovers: data.handovers,
            even_light: EvenLight {
                scene: data.bounced_light,
                grade: data.grade,
                last_exposure: None,
            },
        };
    }

    /// Hands the volumes of light probes to the frame, when they changed. With the first one,
    /// or in a scene with probes at its surfaces, the frame is put together again with a surface
    /// shader that reads them.
    pub(super) fn probe_volumes(
        &mut self,
        data: &ExtractedSceneData,
        now: &mut Arc<[VolumePlace]>,
    ) {
        let reads = !data.probe_volumes.is_empty() || self.features.has_surface_probes();
        if reads && self.features.read_probe_volumes() {
            self.rebuild_pipeline();
        }
        if **now != *data.probe_volumes {
            *now = Arc::from(data.probe_volumes.as_slice());
        }
    }
}
