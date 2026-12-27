//! The features that work on the finished picture, chosen from the configuration.

use super::{set, FrameFeatures};
use crate::film::{FilmOfPass, FilmParts};
use crate::pipeline_builder::post::{LastSettings, ToneSettings};
use crate::pipeline_config::RenderConfig;
use crate::rounding::Dithering;
use crate::slots::{Bloom, Exposure, LocalExposure, Smoothing};

impl FrameFeatures {
    /// Whether the picture is seen through a lens. The colours of a debug view are values to be
    /// read, so it stays sharp.
    pub(super) fn has_lens(&self, config: &RenderConfig) -> bool {
        self.scene_look.lens && config.debug.mode.is_none()
    }

    /// The film of the scene. The colours of a debug view are values to be read.
    fn film(&mut self, config: &RenderConfig) -> FilmOfPass {
        let shown = config.debug.mode.is_none();
        let film = shown.then_some(self.scene_look.film);
        let FilmParts {
            grain, vignette, ..
        } = film.unwrap_or_default();
        if grain {
            self.grain.get_or_insert_default();
        } else {
            self.grain = None;
        }
        FilmOfPass {
            grain: self.grain.clone(),
            vignette,
        }
    }

    /// The noise before the rounding: that of the scene, if it chooses one, or that of the
    /// project. The colours of a debug view are values to be read and get none.
    fn dithering(&self, config: &RenderConfig) -> Dithering {
        if config.debug.mode.is_some() {
            return Dithering::Off;
        }
        let of_scene = self.scene_look.film.dithering;
        of_scene.in_project(config.output.dithering)
    }

    pub(super) fn update_post(&mut self, config: &RenderConfig) {
        let lens = self.has_lens(config);
        set(&mut self.lens, lens.then_some(()));
        set(
            &mut self.smoothing,
            Some(config.smoothing == Smoothing::Temporal),
        );
        set(
            &mut self.exposure,
            match config.exposure {
                Exposure::Adapting(settings) => Some(settings),
                Exposure::Fixed => None,
            },
        );
        let local = match config.local_exposure {
            LocalExposure::BilateralGrid(settings) => Some(settings),
            LocalExposure::None => None,
        };
        set(&mut self.local_exposure, local.map(|_| ()));
        let bloom = match config.bloom {
            Bloom::Glow(settings) => Some(settings.in_scene(self.scene_look.bloom)),
            Bloom::None => None,
        }
        .filter(|settings| settings.part() > 0.0);
        let smoothed = config.smoothing == Smoothing::Temporal;
        set(&mut self.bloom, bloom.map(|settings| (settings, smoothed)));
        // A debug view replaces the picture after bloom; the glow of the scene stays out of it.
        let glow = if config.debug.mode.is_some() {
            0.0
        } else {
            bloom.unwrap_or_default().part()
        };
        // The colours of a debug view are values to be read: it has neither the grading of the
        // scene nor the curve that the scene chose.
        let grade = self
            .scene_look
            .grade
            .filter(|_| config.debug.mode.is_none());
        let of_scene = grade.map(|grade| grade.tone_curve).unwrap_or_default();
        let tone = ToneSettings {
            curve: of_scene.in_project(config.tonemapping),
            bloom_intensity: glow,
            exposure: config.output.exposure,
            grade,
            local,
            film: self.film(config),
            dithering: self.dithering(config),
            sharpness: Self::sharpness(config),
        };
        set(&mut self.tonemapping, Some(tone));
        self.update_display(config);
    }

    /// The sharpness of the project. The colours of a debug view are values to be read, also in a
    /// scene that sharpens: it has none.
    fn sharpness(config: &RenderConfig) -> Option<f32> {
        let read = config.debug.mode.is_some();
        (!read).then_some(config.output.sharpness)
    }

    /// What brings the finished picture to the display, and the features of the game.
    fn update_display(&mut self, config: &RenderConfig) {
        let last = LastSettings {
            grain: self.grain.clone(),
            dithering: self.dithering(config),
        };
        set(
            &mut self.fast_smoothing,
            match config.smoothing {
                Smoothing::Fast(settings) => Some((settings, last.clone())),
                Smoothing::Temporal | Smoothing::None | Smoothing::FixedView(_) => None,
            },
        );
        let to_display = self.fast_smoothing.is_none();
        set(&mut self.to_display, to_display.then_some(last));
        self.added.clone_from(&config.added);
    }
}
