//! The features of a frame, and the one place that turns the configuration into them.

use super::compute::FromDepth;
use super::debug::DebugViews;
use super::post::{AdaptingExposure, FastSmoothing, Glow, SmoothingAndScale, ToneCurve};
use super::scene::{
    Cascades, Probes, ScreenSpaceContactShadows, ScreenSpaceOcclusion, ScreenSpaceReflections,
    SharedLampMaps, SortedBlended, SurfaceDepth, SurfaceLight,
};
use crate::feature::{Reads, RenderFeature};
use crate::pipeline_config::{AntiAliasingMode, DebugVisualization, RenderConfig};
use crate::slots::{
    Bloom, ContactShadows, Exposure, IndirectLight, LampShadows, Occlusion, Smoothing, SunShadows,
    Surface, Transparent,
};

/// The features of the frame, in the order in which they add their passes.
///
/// It lives as long as the renderer, so that a feature that stays chosen keeps its passes,
/// and what they measured, when the frame is put together again. [`Self::update`] is the one
/// place that turns the configuration into features.
#[derive(Default)]
pub struct FrameFeatures {
    sun_shadows: Option<Cascades>,
    lamp_shadows: Option<SharedLampMaps>,
    indirect_light: Option<Probes>,
    surface_depth: Option<SurfaceDepth>,
    from_depth: Option<FromDepth>,
    occlusion: Option<ScreenSpaceOcclusion>,
    contact_shadows: Option<ScreenSpaceContactShadows>,
    surface_light: Option<SurfaceLight>,
    reflections: Option<ScreenSpaceReflections>,
    transparent: Option<SortedBlended>,
    smoothing: Option<SmoothingAndScale>,
    exposure: Option<AdaptingExposure>,
    bloom: Option<Glow>,
    debug_views: Option<DebugViews>,
    tonemapping: Option<ToneCurve>,
    fast_smoothing: Option<FastSmoothing>,
}

impl FrameFeatures {
    /// Chooses the features of `config`. A feature that stays chosen is kept with what it
    /// measured; one that is no longer chosen is dropped, since it would miss what changes
    /// until it is chosen again.
    pub fn update(&mut self, config: &RenderConfig) {
        self.update_scene(config);
        let temporal = config.smoothing == Smoothing::Temporal;
        self.smoothing = Some(SmoothingAndScale { temporal });
        match (config.exposure, self.exposure.as_mut()) {
            (Exposure::Fixed, _) => self.exposure = None,
            (Exposure::Adapting(settings), Some(exposure)) => exposure.configure(settings),
            (Exposure::Adapting(settings), None) => {
                self.exposure = Some(AdaptingExposure::new(settings));
            }
        }
        self.bloom = match config.bloom {
            Bloom::Glow(settings) => Some(Glow { settings }),
            Bloom::None => None,
        };
        self.debug_views = Some(DebugViews {
            depth_pyramid: config.debug.mode == Some(DebugVisualization::HiZ),
        });
        self.tonemapping = Some(ToneCurve);
        self.fast_smoothing = match config.smoothing {
            Smoothing::Fast(settings) => Some(FastSmoothing {
                settings,
                mode: AntiAliasingMode::FXAA,
            }),
            Smoothing::Temporal | Smoothing::None => None,
        };
    }

    /// The features from the shadows to the transparent objects.
    fn update_scene(&mut self, config: &RenderConfig) {
        let deferred = config.surface == Surface::Deferred;
        self.sun_shadows = match config.sun_shadows {
            SunShadows::Cascades(cascades) => Some(Cascades { cascades }),
            SunShadows::None => None,
        };
        self.lamp_shadows = match config.lamp_shadows {
            LampShadows::SharedMaps { resolution } => Some(SharedLampMaps { resolution }),
            LampShadows::None => None,
        };
        match config.indirect_light {
            IndirectLight::SkyOnly => self.indirect_light = None,
            IndirectLight::Probes if self.indirect_light.is_none() => {
                self.indirect_light = Some(Probes::default());
            }
            IndirectLight::Probes => {}
        }
        self.surface_depth = Some(SurfaceDepth { deferred });
        self.from_depth = Some(FromDepth);
        self.occlusion = match &config.occlusion {
            Occlusion::ScreenSpace(settings) => Some(ScreenSpaceOcclusion {
                settings: settings.clone(),
            }),
            Occlusion::None => None,
        };
        let sun = config.sun_shadows != SunShadows::None;
        let contact = matches!(config.contact_shadows, ContactShadows::ScreenSpace(_));
        self.contact_shadows = (sun && contact).then_some(ScreenSpaceContactShadows);
        self.surface_light = Some(SurfaceLight { deferred });
        self.reflections = config
            .ssr_settings()
            .map(|settings| ScreenSpaceReflections { settings });
        self.transparent =
            (config.transparent == Transparent::SortedBlended).then_some(SortedBlended);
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
        let mut config = RenderConfig::default();
        let mut adapting = crate::AutoExposure::default();
        config.exposure = Exposure::Adapting(adapting);
        config.indirect_light = IndirectLight::Probes;
        let mut features = FrameFeatures::default();
        features.update(&config);
        let probes = Arc::clone(&features.indirect_light.as_ref().expect("chosen").node());

        adapting.speed_to_dark = 2.0;
        config.exposure = Exposure::Adapting(adapting);
        config.bloom = Bloom::Glow(crate::BloomSettings::default());
        features.update(&config);
        let kept = features
            .indirect_light
            .as_ref()
            .expect("still chosen")
            .node();
        assert!(Arc::ptr_eq(&probes, &kept));
        let exposure = features.exposure.as_ref().expect("still chosen");
        assert_eq!(exposure.settings().speed_to_dark, 2.0);

        config.indirect_light = IndirectLight::SkyOnly;
        features.update(&config);
        assert!(features.indirect_light.is_none());
    }
}
