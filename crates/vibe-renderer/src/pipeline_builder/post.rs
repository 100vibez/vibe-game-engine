//! The features that work on the finished picture of the scene.

use std::sync::{Arc, Mutex};

use super::frame::{FrameBuilder, Slot};
use super::FrameTargets;
use crate::bloom::BloomSettings;
use crate::feature::{Reads, RenderFeature};
use crate::fxaa::FxaaSettings;
use crate::graph::RenderPassBuilder;
use crate::pass::{
    AAPass, BloomPass, ExposurePass, ScalePass, ScaleSource, TemporalPass, TonemapPass,
};
use crate::pipeline_config::{AntiAliasingMode, AutoExposure};

/// SmoothingAndScale of edges, and the step from the render size to the size of the display.
pub(super) struct SmoothingAndScale {
    /// Temporal anti-aliasing: the picture is mixed with the pictures before it.
    pub temporal: bool,
}

impl RenderFeature for SmoothingAndScale {
    fn name(&self) -> &'static str {
        "smoothing"
    }

    fn reads(&self) -> Reads {
        Reads {
            motion: self.temporal,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        if self.temporal {
            taa(frame, targets);
        }
        if targets.scales() {
            scale(frame, targets);
        }
    }
}

fn taa(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let motion = targets.motion_vectors;
    let Some(motion) = frame.need("taa", "motion vectors", motion) else {
        return;
    };
    let hdr = targets.hdr;
    let (width, height) = (frame.plan.width, frame.plan.height);
    let pass = RenderPassBuilder::new("taa")
        .read_many([hdr, targets.depth, motion])
        .write(hdr);
    frame.add(pass, targets, move |ctx| {
        TemporalPass::new(ctx.device, width, height)
    });
}

/// From the render size to the size of the display, after temporal anti-aliasing.
fn scale(frame: &mut FrameBuilder, targets: &FrameTargets) {
    let pass = RenderPassBuilder::new("scale")
        .read(targets.hdr)
        .add_color_attachment(targets.display_hdr, None)
        .write(targets.display_hdr);
    frame.add_into_display(pass, targets, |ctx| {
        ScalePass::new(ctx.device, ScaleSource::Frame)
    });
}

/// The exposure follows the brightness of the picture. What it measured is kept when the
/// frame is put together again.
pub(super) struct AdaptingExposure {
    settings: AutoExposure,
    node: Slot<ExposurePass>,
}

impl AdaptingExposure {
    pub fn new(settings: AutoExposure) -> Self {
        Self {
            settings,
            node: Arc::new(Mutex::new(None)),
        }
    }

    #[cfg(test)]
    pub fn settings(&self) -> AutoExposure {
        self.settings
    }

    /// New settings, for the exposure that was measured so far.
    pub fn configure(&mut self, settings: AutoExposure) {
        self.settings = settings;
        if let Some(pass) = self.node.lock().expect("exposure lock poisoned").as_mut() {
            pass.set_settings(settings);
        }
    }
}

impl RenderFeature for AdaptingExposure {
    fn name(&self) -> &'static str {
        "exposure"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let exposure = frame.graph.declare_pass_buffer("exposure");
        let settings = self.settings;
        let node = Arc::clone(&self.node);
        let pass = RenderPassBuilder::new("exposure")
            .read(targets.display_hdr)
            .write_buffer(exposure);
        frame.add_display(pass, targets, node, move |ctx| {
            ExposurePass::new(ctx.device, settings)
        });
        targets.exposure = Some(exposure);
    }
}

/// A glow around bright parts of the picture.
pub(super) struct Glow {
    pub settings: BloomSettings,
}

impl RenderFeature for Glow {
    fn name(&self) -> &'static str {
        "bloom"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let bloom = frame.graph.declare_pass_texture("bloom");
        let settings = self.settings.clone();
        let (width, height) = (frame.plan.display_width, frame.plan.display_height);
        let pass = RenderPassBuilder::new("bloom")
            .read(targets.display_hdr)
            .write(bloom);
        let pass = read_exposure(pass, targets);
        frame.add_display(pass, targets, Arc::new(Mutex::new(None)), move |ctx| {
            BloomPass::new(ctx.device, width, height, &settings)
        });
        targets.bloom = Some(bloom);
    }
}

/// The exposure, for the passes that read it when there is one.
fn read_exposure(pass: RenderPassBuilder, targets: &FrameTargets) -> RenderPassBuilder {
    match targets.exposure {
        Some(exposure) => pass.read_buffer(exposure),
        None => pass,
    }
}

/// From the range of light of the scene to the range of the screen. The curve is read in
/// every frame.
pub(super) struct ToneCurve;

impl RenderFeature for ToneCurve {
    fn name(&self) -> &'static str {
        "tone mapping"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let target = targets.ldr_output.unwrap_or(targets.output);
        let plan = frame.plan;
        let read = [Some(targets.display_hdr), targets.bloom];
        let pass = RenderPassBuilder::new("tonemap")
            .add_color_attachment(target, None)
            .read_many(read.into_iter().flatten())
            .write(target);
        let pass = read_exposure(pass, targets);
        frame.add_display(pass, targets, Arc::new(Mutex::new(None)), move |ctx| {
            TonemapPass::with_size(
                ctx.device,
                ctx.queue,
                plan.surface_format,
                plan.display_width,
                plan.display_height,
            )
        });
    }
}

/// Fast smoothing of edges (FXAA). It reads the tone mapped picture, so it comes last.
pub(super) struct FastSmoothing {
    pub settings: FxaaSettings,
    /// How edges are smoothed at first. With temporal anti-aliasing in the frame as well, a
    /// game starts with it and can switch between the two while it runs.
    pub mode: AntiAliasingMode,
}

impl RenderFeature for FastSmoothing {
    fn name(&self) -> &'static str {
        "fast smoothing"
    }

    fn reads(&self) -> Reads {
        Reads {
            tone_mapped: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let ldr = targets.ldr_output;
        let Some(ldr) = frame.need("aa", "the tone mapped picture", ldr) else {
            return;
        };
        let plan = frame.plan;
        let (settings, mode) = (self.settings, self.mode);
        let pass = RenderPassBuilder::new("aa").read(ldr).write(targets.output);
        frame.add(pass, targets, move |ctx| {
            AAPass::new(
                ctx.device,
                plan.display_width,
                plan.display_height,
                plan.surface_format,
                mode,
                settings,
            )
        });
    }
}
