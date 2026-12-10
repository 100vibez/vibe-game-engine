//! The features of a frame, and the one place that turns the configuration into them.

use super::compute::FromDepth;
use super::debug::DebugViews;
use super::post::{Bloom, Exposure, FastSmoothing, Smoothing, Tonemapping};
use super::scene::{
    ContactShadows, IndirectLight, LampShadows, Occlusion, Reflections, SunShadows, SurfaceDepth,
    SurfaceLight, Transparent,
};
use crate::feature::{Reads, RenderFeature};
use crate::pipeline_config::{
    AntiAliasingMode, DebugVisualization, PipelineTemplate, RenderPipelineConfig,
};

/// The features of the frame, in the order in which they add their passes.
///
/// It lives as long as the renderer, so that a feature that stays chosen keeps its passes,
/// and what they measured, when the frame is put together again. [`Self::update`] is the one
/// place that turns the configuration into features.
#[derive(Default)]
pub struct FrameFeatures {
    sun_shadows: Option<SunShadows>,
    lamp_shadows: Option<LampShadows>,
    indirect_light: Option<IndirectLight>,
    surface_depth: Option<SurfaceDepth>,
    from_depth: Option<FromDepth>,
    occlusion: Option<Occlusion>,
    contact_shadows: Option<ContactShadows>,
    surface_light: Option<SurfaceLight>,
    reflections: Option<Reflections>,
    transparent: Option<Transparent>,
    smoothing: Option<Smoothing>,
    exposure: Option<Exposure>,
    bloom: Option<Bloom>,
    debug_views: Option<DebugViews>,
    tonemapping: Option<Tonemapping>,
    fast_smoothing: Option<FastSmoothing>,
}

impl FrameFeatures {
    /// Chooses the features of `config`. A feature that stays chosen is kept with what it
    /// measured; one that is no longer chosen is dropped, since it would miss what changes
    /// until it is chosen again.
    pub fn update(&mut self, config: &RenderPipelineConfig) {
        self.update_scene(config);
        let features = &config.features;
        self.smoothing = Some(Smoothing {
            temporal: features.taa,
        });
        match (features.auto_exposure, self.exposure.as_mut()) {
            (false, _) => self.exposure = None,
            (true, Some(exposure)) => exposure.configure(config.output.auto_exposure),
            (true, None) => self.exposure = Some(Exposure::new(config.output.auto_exposure)),
        }
        self.bloom = features.bloom.then(|| Bloom {
            settings: config.bloom.clone(),
        });
        self.debug_views = Some(DebugViews {
            depth_pyramid: config.debug.mode == Some(DebugVisualization::HiZ),
        });
        self.tonemapping = Some(Tonemapping);
        let mode = if features.taa {
            AntiAliasingMode::TAA
        } else {
            AntiAliasingMode::FXAA
        };
        self.fast_smoothing = features.fxaa.then_some(FastSmoothing {
            settings: config.fxaa,
            mode,
        });
    }

    /// The features from the shadows to the transparent objects.
    fn update_scene(&mut self, config: &RenderPipelineConfig) {
        let features = &config.features;
        let shadows = &config.shadows;
        let deferred = config.template == PipelineTemplate::Deferred;
        self.sun_shadows = features.shadows.then_some(SunShadows {
            cascades: shadows.cascades,
        });
        self.lamp_shadows = features.shadows.then_some(LampShadows {
            resolution: shadows.lamp_resolution,
        });
        if !features.indirect_light {
            self.indirect_light = None;
        } else if self.indirect_light.is_none() {
            self.indirect_light = Some(IndirectLight::default());
        }
        self.surface_depth = Some(SurfaceDepth { deferred });
        self.from_depth = Some(FromDepth);
        self.occlusion = features.ssao.then(|| Occlusion {
            settings: config.ssao.clone(),
        });
        let contact_shadows = features.shadows && features.contact_shadows;
        self.contact_shadows = contact_shadows.then_some(ContactShadows);
        self.surface_light = Some(SurfaceLight { deferred });
        self.reflections = features.ssr.then(|| Reflections {
            settings: config.ssr_settings(),
        });
        self.transparent = Some(Transparent);
    }

    /// The chosen features, in the order in which they add their passes.
    pub(crate) fn in_order(&mut self) -> Vec<&mut dyn RenderFeature> {
        [
            chosen(&mut self.sun_shadows),
            chosen(&mut self.lamp_shadows),
            chosen(&mut self.indirect_light),
            chosen(&mut self.surface_depth),
            chosen(&mut self.from_depth),
            chosen(&mut self.occlusion),
            chosen(&mut self.contact_shadows),
            chosen(&mut self.surface_light),
            chosen(&mut self.reflections),
            chosen(&mut self.transparent),
            chosen(&mut self.smoothing),
            chosen(&mut self.exposure),
            chosen(&mut self.bloom),
            chosen(&mut self.debug_views),
            chosen(&mut self.tonemapping),
            chosen(&mut self.fast_smoothing),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What the chosen features read that is made only on request.
    pub(crate) fn reads(&mut self) -> Reads {
        self.in_order()
            .iter()
            .fold(Reads::NOTHING, |reads, feature| reads.and(feature.reads()))
    }
}

fn chosen<F: RenderFeature>(feature: &mut Option<F>) -> Option<&mut dyn RenderFeature> {
    feature
        .as_mut()
        .map(|feature| feature as &mut dyn RenderFeature)
}

impl std::fmt::Debug for FrameFeatures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameFeatures").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn a_feature_that_stays_chosen_is_kept_and_one_that_is_not_is_dropped() {
        let mut config = RenderPipelineConfig::default();
        config.features.auto_exposure = true;
        config.features.indirect_light = true;
        let mut features = FrameFeatures::default();
        features.update(&config);
        let probes = Arc::clone(&features.indirect_light.as_ref().expect("chosen").node());

        config.output.auto_exposure.speed_to_dark = 2.0;
        config.features.bloom = true;
        features.update(&config);
        let kept = features
            .indirect_light
            .as_ref()
            .expect("still chosen")
            .node();
        assert!(Arc::ptr_eq(&probes, &kept));
        let exposure = features.exposure.as_ref().expect("still chosen");
        assert_eq!(exposure.settings().speed_to_dark, 2.0);

        config.features.indirect_light = false;
        features.update(&config);
        assert!(features.indirect_light.is_none());
    }
}
