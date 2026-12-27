//! The features that work on the finished picture of the scene.

use std::sync::{Arc, Mutex};

use super::background::stored_to_light;
use super::frame::{FrameBuilder, FramePlan, KeptNode, KeptPass, Version, TONE_MAPPED_FORMAT};
use super::making::PassGpu;
use super::FrameTargets;
use crate::bloom::BloomSettings;
use crate::feature::{Reads, RenderFeature};
use crate::film::{FilmOfPass, Grain};
use crate::fixed_view::shown_in;
use crate::fxaa::FxaaSettings;
use crate::grading::SceneGrade;
use crate::graph::RenderPassBuilder;
use crate::local_exposure::LocalExposureSettings;
use crate::pass::{AAPass, BloomPass, ExposurePass, Framed, ScalePass, TemporalPass, TonemapPass};
use crate::pipeline_config::{AntiAliasingMode, AutoExposure, Tonemapping};
use crate::rounding::Dithering;

/// Smoothing of edges, and the step from the render size to the size of the display.
pub(super) struct SmoothingAndScale {
    /// Temporal anti-aliasing: the picture is mixed with the pictures before it.
    settings: bool,
    passes: (KeptPass<TemporalPass>, KeptPass<ScalePass>),
}

version!(SmoothingAndScale, bool);

impl RenderFeature for SmoothingAndScale {
    fn name(&self) -> &'static str {
        "smoothing"
    }

    fn reads(&self) -> Reads {
        Reads {
            motion: self.settings,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        if self.settings {
            let node = self.passes.0.node(frame.plan(), &());
            taa(frame, targets, node);
        } else {
            // Its history would be old when temporal anti-aliasing is chosen again.
            self.passes.0 = KeptPass::default();
        }
        if targets.scales() {
            let node = self.passes.1.node(frame.plan(), &());
            scale(frame, targets, node);
        }
    }
}

fn taa(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<TemporalPass>) {
    let motion = targets.motion_vectors;
    let Some(motion) = frame.need("taa", "motion vectors", motion) else {
        return;
    };
    let hdr = targets.hdr;
    let (width, height) = (frame.plan().width, frame.plan().height);
    let pass = RenderPassBuilder::new("taa")
        .read_many([hdr, targets.depth, motion])
        .write(hdr);
    frame.add_kept(pass, targets, node, move |gpu| {
        TemporalPass::new(gpu.device, width, height)
    });
}

/// From the render size to the size of the display, after temporal anti-aliasing.
fn scale(frame: &mut FrameBuilder, targets: &FrameTargets, node: KeptNode<ScalePass>) {
    let pass = RenderPassBuilder::new("scale")
        .read(targets.hdr)
        .add_color_attachment(targets.display_hdr, None)
        .write(targets.display_hdr);
    let framed = framed(&frame.plan());
    frame.add_into_display(pass, targets, node, move |gpu| {
        ScalePass::new(gpu.device, framed)
    });
}

/// Where a fixed view goes in the display, if the frame has one.
pub(super) fn framed(plan: &FramePlan) -> Option<Framed> {
    let border = plan.border?;
    let picture = (plan.width, plan.height);
    let shown = shown_in(picture, (plan.display_width, plan.display_height));
    Some(Framed {
        rect: [shown.corner.x, shown.corner.y, shown.size.x, shown.size.y],
        border: border.map(stored_to_light),
        nearest: shown.factor >= 1.0,
    })
}

/// Whether the picture of the camera reaches all edges of the display.
#[allow(clippy::cast_precision_loss)]
fn fills_the_display(plan: &FramePlan) -> bool {
    let display = [plan.display_width as f32, plan.display_height as f32];
    framed(plan).is_none_or(|framed| framed.rect == [0.0, 0.0, display[0], display[1]])
}

/// The exposure follows the brightness of the picture. What it measured is kept when the
/// frame is put together again, for another size or other settings.
pub(super) struct AdaptingExposure {
    settings: AutoExposure,
    node: KeptNode<ExposurePass>,
}

impl AdaptingExposure {
    #[cfg(test)]
    pub fn settings(&self) -> AutoExposure {
        self.settings
    }
}

impl Version for AdaptingExposure {
    type Settings = AutoExposure;

    fn new(settings: AutoExposure) -> Self {
        Self {
            settings,
            node: Arc::new(Mutex::new(None)),
        }
    }

    /// New settings, for the exposure that was measured so far.
    fn configure(&mut self, settings: AutoExposure) {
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
        let exposure = frame.declare_buffer("exposure");
        let settings = self.settings;
        let node = Arc::clone(&self.node);
        let pass = RenderPassBuilder::new("exposure")
            .read(targets.display_hdr)
            .write_buffer(exposure);
        frame.add_display(pass, targets, node, move |gpu| {
            ExposurePass::new(gpu.device, settings)
        });
        targets.exposure = Some(exposure);
    }
}

/// A glow around bright parts of the picture.
pub(super) struct Glow {
    /// The settings, and whether temporal smoothing has worked on the picture.
    settings: (BloomSettings, bool),
    passes: KeptPass<BloomPass>,
}

version!(Glow, (BloomSettings, bool));

impl RenderFeature for Glow {
    fn name(&self) -> &'static str {
        "bloom"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let bloom = frame.declare_texture("bloom");
        let (mut settings, smoothed) = self.settings;
        let (width, height) = (frame.plan().display_width, frame.plan().display_height);
        if !fills_the_display(&frame.plan()) {
            // The camera sees nothing where the display ends, only the border of the view.
            settings.edge = 0.0;
        }
        let pass = RenderPassBuilder::new("bloom")
            .read(targets.display_hdr)
            .write(bloom);
        let pass = read_exposure(pass, targets);
        let node = self.passes.node(frame.plan(), &());
        if let Some(kept) = node.lock().expect("bloom lock poisoned").as_mut() {
            kept.update_settings(&settings, smoothed);
        }
        frame.add_display(pass, targets, node, move |gpu| {
            BloomPass::new(gpu.device, width, height, &settings, smoothed)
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

/// What tone mapping is told. A change needs no new pass.
#[derive(Clone, PartialEq)]
pub(super) struct ToneSettings {
    pub curve: Tonemapping,
    /// The weight of bloom in the picture, when there is bloom.
    pub bloom_intensity: f32,
    /// The exposure in stops of the output.
    pub exposure: f32,
    /// The colour grading of the scene, if it has one.
    pub grade: Option<SceneGrade>,
    /// How bright regions get an exposure of their own, when they do.
    pub local: Option<LocalExposureSettings>,
    /// The film of the scene.
    pub film: FilmOfPass,
    /// The noise before the rounding to the steps of the target.
    pub dithering: Dithering,
    /// The sharpness of the project, or `None` where nothing may sharpen.
    pub sharpness: Option<f32>,
}

impl ToneSettings {
    fn apply(&self, pass: &mut TonemapPass) {
        pass.set_mode(self.curve);
        pass.set_bloom_intensity(self.bloom_intensity);
        pass.set_exposure(2.0_f32.powf(self.exposure));
        pass.set_grade(self.grade);
        pass.set_dithering(self.dithering);
        pass.set_sharpness(self.sharpness);
        if let Some(local) = self.local {
            pass.set_local_exposure(local);
        }
    }
}

/// From the range of light of the scene to the range of the screen.
pub(super) struct ToneCurve {
    settings: ToneSettings,
    passes: KeptPass<TonemapPass, (bool, FilmOfPass, bool)>,
}

impl Version for ToneCurve {
    type Settings = ToneSettings;

    fn new(settings: ToneSettings) -> Self {
        Self {
            settings,
            passes: KeptPass::default(),
        }
    }

    fn configure(&mut self, settings: ToneSettings) {
        self.settings = settings;
    }
}

impl RenderFeature for ToneCurve {
    fn name(&self) -> &'static str {
        "tone mapping"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let target = targets.ldr_output.unwrap_or(targets.output);
        let plan = frame.plan();
        let read = [
            Some(targets.display_hdr),
            targets.bloom,
            targets.local_exposure,
        ];
        let pass = RenderPassBuilder::new("tonemap")
            .add_color_attachment(target, None)
            .read_many(read.into_iter().flatten())
            .write(target);
        let pass = read_exposure(pass, targets);
        let settings = self.settings.clone();
        let mut film = settings.film.clone();
        // A pass after this one is the last: it adds the grain and rounds the picture.
        let is_last = targets.ldr_output.is_none();
        if !is_last {
            film.grain = None;
        }
        // With local exposure, with each part of the film, and as the last pass or not, the pass
        // has another pipeline.
        let made_for = (settings.local.is_some(), film.clone(), is_last);
        let node = self.passes.node(plan, &made_for);
        if let Some(kept) = node.lock().expect("tone mapping lock poisoned").as_mut() {
            settings.apply(kept);
        }
        frame.add_display(pass, targets, node, move |gpu| {
            let film = film.clone();
            let mut pass = if is_last {
                TonemapPass::with_film(gpu.device, gpu.queue, plan.surface_format, film)
            } else {
                TonemapPass::with_film(gpu.device, gpu.queue, TONE_MAPPED_FORMAT, film)
                    .before_a_last_pass()
            }
            .sized(plan.display_width, plan.display_height);
            if settings.local.is_some() {
                pass.use_local_exposure(gpu.device);
            }
            settings.apply(&mut pass);
            pass
        });
    }
}

/// The tone mapped picture to the display, when tone mapping drew it into a texture of its
/// own and no fast smoothing takes it there. Only a feature of the game after tone mapping
/// asks for such a texture without fast smoothing.
pub(super) struct ToDisplay {
    settings: LastSettings,
    passes: KeptPass<AAPass, Option<Grain>>,
}

version!(ToDisplay, LastSettings);

/// What the last pass of a frame is told, when tone mapping is not that pass.
#[derive(Clone, PartialEq)]
pub(super) struct LastSettings {
    /// The grain of the scene, which the last pass adds. Another grain needs a new pass.
    pub grain: Option<Grain>,
    /// The noise before the rounding to the steps of the display.
    pub dithering: Dithering,
}

impl RenderFeature for ToDisplay {
    fn name(&self) -> &'static str {
        "to the display"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let Some(ldr) = targets.ldr_output else {
            return;
        };
        let plan = frame.plan();
        let pass = RenderPassBuilder::new("to_display")
            .read(ldr)
            .write(targets.output);
        let node = self.passes.node(plan, &self.settings.grain);
        let last = self.settings.clone();
        if let Some(kept) = node.lock().expect("last pass lock poisoned").as_mut() {
            kept.set_dithering(last.dithering);
        }
        frame.add_kept(pass, targets, node, move |gpu| {
            let off = (AntiAliasingMode::Off, FxaaSettings::default());
            last_pass(gpu, &plan, off, last.clone())
        });
    }
}

/// Fast smoothing of edges (FXAA). It reads the tone mapped picture, so it comes last.
pub(super) struct FastSmoothing {
    settings: (FxaaSettings, LastSettings),
    passes: KeptPass<AAPass, (FxaaSettings, Option<Grain>)>,
}

version!(FastSmoothing, (FxaaSettings, LastSettings));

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
        let plan = frame.plan();
        let pass = RenderPassBuilder::new("aa").read(ldr).write(targets.output);
        let (settings, last) = self.settings.clone();
        let node = self.passes.node(plan, &(settings, last.grain.clone()));
        if let Some(kept) = node.lock().expect("last pass lock poisoned").as_mut() {
            kept.set_dithering(last.dithering);
        }
        frame.add_kept(pass, targets, node, move |gpu| {
            let fast = (AntiAliasingMode::FXAA, settings);
            last_pass(gpu, &plan, fast, last.clone())
        });
    }
}

/// The pass that takes the tone mapped picture to the display, with grain if the scene has it,
/// and rounds it to the steps of the display.
fn last_pass(
    gpu: PassGpu<'_>,
    plan: &FramePlan,
    smoothing: (AntiAliasingMode, FxaaSettings),
    last: LastSettings,
) -> AAPass {
    let film = FilmOfPass {
        grain: last.grain,
        vignette: false,
    };
    let size = (plan.display_width, plan.display_height);
    let mut pass = AAPass::with_film(gpu.device, size, plan.surface_format, smoothing, film);
    pass.set_dithering(last.dithering);
    pass
}

#[cfg(test)]
mod tests {
    use super::super::tests::passes_of;
    use super::super::{build_forward_plus_pipeline, RenderWorldData};
    use super::*;
    use crate::{FixedView, FrameFeatures, RenderConfig, Smoothing};

    fn fixed(view: FixedView) -> RenderConfig {
        RenderConfig {
            smoothing: Smoothing::FixedView(view),
            ..RenderConfig::for_2d()
        }
    }

    fn plan(config: &RenderConfig, window: (u32, u32)) -> FramePlan {
        let world = RenderWorldData {
            target_size: window,
            ..Default::default()
        };
        FrameBuilder::new(config, &world, Reads::NOTHING).0.plan()
    }

    // REQ-RND-064, criterion 1
    #[test]
    fn req_rnd_064_a_fixed_view_adds_one_pass_that_shows_it_with_the_nearest_pixel() {
        let view = FixedView::new(320, 180).with_border([255, 0, 0]);
        let passes = passes_of(&fixed(view)).expect("the frame is put together");
        assert_eq!(passes, ["background", "scale", "tonemap"]);

        // REQ-RND-106: what is beside such a picture glows into it only where it fills the window.
        for (window, fills) in [((1280, 720), true), ((1366, 768), false)] {
            assert_eq!(fills_the_display(&plan(&fixed(view), window)), fills);
        }

        let world = RenderWorldData {
            target_size: (320, 180),
            ..Default::default()
        };
        let features = &mut FrameFeatures::default();
        let same_size = build_forward_plus_pipeline(&fixed(view), &world, features);
        let same_size = same_size.expect("the frame is put together");
        assert_eq!(same_size.graph.pass_count(), 2, "no pass to scale");

        let shown = |window| framed(&plan(&fixed(view), window)).expect("a fixed view");
        let wide = shown((1300, 750));
        assert_eq!(wide.rect, [10.0, 15.0, 1280.0, 720.0]);
        assert_eq!(wide.border, [1.0, 0.0, 0.0]);
        assert!(wide.nearest);
        let small = shown((160, 180));
        assert_eq!(small.rect, [0.0, 45.0, 160.0, 90.0]);
        assert!(!small.nearest, "a linear filter where it is made smaller");
        assert_eq!(framed(&plan(&RenderConfig::for_2d(), (1300, 750))), None);
    }
}
