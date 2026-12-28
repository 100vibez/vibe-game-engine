//! Whether the picture of a [`SceneRenderer`] has settled (REQ-RND-053, ADR-0045).

use vibe_renderer::{Exposure, RenderConfig, Smoothing};

use super::SceneRenderer;

/// The pictures that temporal smoothing mixes at most: `MAX_FRAMES` of `temporal.wgsl`.
///
/// Things of half a pixel need about 100 pictures until they are calm, and thinner ones several
/// hundred (ADR-0186). They are not waited for: a picture that is no longer drawn anew cannot flicker.
const TEMPORAL_PICTURES: u32 = 32;

/// The time, in seconds at a speed of 1, after which adapting exposure is as close to its
/// goal as a colour of 8 bits can show: e^-5.5 is less than half a level of 255.
const ADAPTATION: f32 = 5.5;

/// How long the camera, the scene, the size and the configuration have stayed as they are.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Still {
    pictures: u32,
    seconds: f32,
}

impl Still {
    /// Something changed: the pictures from now on start again.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// A picture was drawn, `seconds` after the one before.
    pub(super) fn add(&mut self, seconds: f32) {
        self.pictures = self.pictures.saturating_add(1);
        self.seconds += seconds.max(0.0);
    }
}

impl SceneRenderer {
    /// Changes the configuration of the next pictures. The models and pictures that are
    /// loaded stay loaded; the passes are put together again. Returns whether it changed.
    pub fn configure(&mut self, config: RenderConfig) -> bool {
        if !self.state.update_pipeline_config(config) {
            return false;
        }
        self.state.rebuild_pipeline();
        self.still.reset();
        true
    }

    /// The configuration that the pictures are drawn with.
    #[must_use]
    pub fn config(&self) -> &RenderConfig {
        &self.state.pipeline_config
    }

    /// How many pictures have been drawn since the camera, the scene, the size or the
    /// configuration last changed: 1 for the first picture after a change, 0 before any.
    /// What a program draws over the pictures from the camera and the scene alone is the same
    /// as for the picture before while this is more than 1.
    #[must_use]
    pub fn pictures_since_change(&self) -> u32 {
        self.still.pictures
    }

    /// Whether the last picture is the one that the renderer goes on drawing while nothing
    /// changes: the effects that go on over several pictures are done. They are temporal
    /// smoothing, which mixes 32 pictures, the probes of light that bounces, which measure
    /// until they rest, adapting exposure, which follows the brightness over seconds, a level of detail that
    /// gives way to another, after which the others start again, and the film grain for another height, which takes four pictures. The pattern of the grain goes
    /// on changing with time while pictures are drawn, and does not count.
    ///
    /// A change of the camera ([`SceneRenderer::look_from`]), of the scene
    /// ([`SceneRenderer::show`]), of the size or of the configuration starts them again.
    /// Before the first picture the renderer has not settled.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        let config = &self.state.pipeline_config;
        let pictures = match config.smoothing {
            Smoothing::Temporal => TEMPORAL_PICTURES,
            Smoothing::Fast(_) | Smoothing::None | Smoothing::FixedView(_) => 1,
        };
        let seconds = match config.exposure {
            Exposure::Adapting(adapting) => {
                ADAPTATION
                    / adapting
                        .speed_to_bright
                        .min(adapting.speed_to_dark)
                        .max(0.01)
            }
            Exposure::Fixed => 0.0,
        };
        self.still.pictures >= pictures
            && self.still.seconds >= seconds
            && !self.state.features.measures_light()
            && !self.state.features.makes_grain()
            && !self.state.changes_levels()
    }
}
