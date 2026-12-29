//! Render graph pipeline builder interfaces.
//!
//! The pipeline builder translates a validated configuration into a render graph
//! definition and compiles it into an executable graph.
//!
//! The frame is put together by its features (`FrameFeatures`), each of which adds its passes.

use std::sync::{Arc, Mutex};

use thiserror::Error;

use crate::graph::{BufferHandle, CompiledGraph, TextureHandle};
use crate::pass::PassResources;
use crate::pipeline_config::{ConfigError, RenderConfig};

/// A version whose feature holds `settings` and `passes`, the passes it keeps.
macro_rules! version {
    ($feature:ty, $settings:ty) => {
        impl Version for $feature {
            type Settings = $settings;

            fn new(settings: $settings) -> Self {
                Self {
                    settings,
                    passes: Default::default(),
                }
            }

            fn configure(&mut self, settings: $settings) {
                self.settings = settings;
            }
        }
    };
}

mod air;
mod background;
mod compute;
mod debug;
mod features;
mod frame;
mod indirect_light;
mod lens;
mod lit_air;
mod local;
mod making;
mod node;
mod open_sky;
mod post;
mod ray_shadows;
mod scene;
mod sprites;
mod text;
mod volume_light;
mod water;

pub use features::{FrameFeatures, SceneLook};
pub use frame::{FrameBuilder, FramePlan, KeptNode, KeptPass, Version};
pub use making::{PassGpu, PassMakers, Unmade};

/// Minimal extracted render data required by pipeline builders.
///
/// This is a placeholder to keep builder interfaces stable while the
/// render world extraction is migrated to a dedicated render world.
#[derive(Debug, Clone)]
pub struct RenderWorldData {
    pub frame_index: u64,
    pub target_size: (u32, u32),
    pub surface_format: wgpu::TextureFormat,
}

impl Default for RenderWorldData {
    fn default() -> Self {
        Self {
            frame_index: 0,
            target_size: (0, 0),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
        }
    }
}

/// Compiled pipeline output from a builder.
pub struct CompiledPipeline {
    pub graph: CompiledGraph,
    /// The handles of the frame. `output`, `hdr`, `display_hdr` and `depth` are those that the
    /// engine hands its textures to, also when a feature put another picture in their place.
    pub resources: FrameTargets,
    pub frame_resources: Arc<Mutex<PassResources>>,
    /// What the passes still have to make for a frame.
    pub makers: PassMakers,
}

/// The textures of the frame that the graph makes, as handles of the graph.
///
/// The builder makes them when the frame is put together. Before each pass, the graph gives the
/// pass their views as `TargetViews`.
#[derive(Debug, Clone)]
pub struct FrameTargets {
    pub output: TextureHandle,
    pub hdr: TextureHandle,
    /// Light at the size of the display, after temporal anti-aliasing. The same handle as
    /// `hdr` when the render size is the size of the display.
    pub display_hdr: TextureHandle,
    /// Whether `hdr` is the picture that a lens has blurred.
    pub after_lens: bool,
    pub depth: TextureHandle,
    pub hiz_pyramid: Option<TextureHandle>,
    pub motion_vectors: Option<TextureHandle>,
    pub ldr_output: Option<TextureHandle>,
    /// View-space normals texture (for SSAO, SSR).
    pub normals: Option<TextureHandle>,
    /// Material roughness texture (for SSR).
    pub roughness: Option<TextureHandle>,
    /// The shadow maps of the sun. Made and kept by the shadows of the sun, like the other
    /// handles below by their passes: the graph only orders the passes by them.
    pub shadow_maps: Option<TextureHandle>,
    /// How the cascades of the sun are read.
    pub cascades: Option<BufferHandle>,
    /// The shadow maps of point and spot lights.
    pub lamp_shadow_maps: Option<TextureHandle>,
    /// How the shadow maps of lamps are read.
    pub lamp_shadows: Option<BufferHandle>,
    /// Visibility of the sized lamp, made by ray queries and filtering.
    pub ray_shadows: Option<TextureHandle>,
    /// The probes with the indirect light: their textures and their buffers.
    pub probes: Option<TextureHandle>,
    /// The volume of how open the sky is.
    pub open_sky: Option<TextureHandle>,
    /// The cubes of the reflection probes, with their boxes.
    pub reflection_probes: Option<TextureHandle>,
    /// The volume of the air between the camera and the surfaces.
    pub air: Option<TextureHandle>,
    /// The light in the air, with a copy of `air` (ADR-0174).
    pub lit_air: Option<TextureHandle>,
    /// Ambient occlusion.
    pub occlusion: Option<TextureHandle>,
    /// The light of the probes at each pixel, for a scene with volumes of probes (ADR-0119).
    pub volume_light: Option<TextureHandle>,
    /// Base colour and metallic, for deferred lighting.
    pub base_color: Option<TextureHandle>,
    /// Light that surfaces send out, for deferred lighting.
    pub emissive: Option<TextureHandle>,
    /// Glow, for the tone mapping.
    pub bloom: Option<TextureHandle>,
    /// The factor for the light, chosen from the brightness of the picture.
    pub exposure: Option<BufferHandle>,
    /// The base brightness for local exposure, for the tone mapping.
    pub local_exposure: Option<TextureHandle>,
}

/// Errors returned while building a render pipeline.
#[derive(Debug, Error)]
pub enum PipelineBuildError {
    #[error("invalid pipeline config: {0}")]
    InvalidConfig(#[from] ConfigError),
    #[error("graph compilation failed: {0}")]
    GraphCompileFailed(String),
    #[error("pipeline builder not implemented")]
    NotImplemented,
    #[error("invalid target size {0}x{1}")]
    InvalidTargetSize(u32, u32),
    /// A pass needs something that no pass before it makes.
    #[error("pass '{pass}' needs {input}, which no pass before it makes")]
    MissingInput {
        pass: &'static str,
        input: &'static str,
    },
}

/// Builder interface for render pipelines.
pub trait PipelineBuilder {
    /// Puts a frame together from the features of `config`. `features` lives as long as the
    /// renderer, so that the features that stay chosen keep what they measured.
    fn build(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        config: &RenderConfig,
        world: &RenderWorldData,
        features: &mut FrameFeatures,
    ) -> Result<CompiledPipeline, PipelineBuildError>;
}

/// Forward+ pipeline builder skeleton.
#[derive(Debug, Default)]
pub struct ForwardPlusBuilder;

impl PipelineBuilder for ForwardPlusBuilder {
    fn build(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        config: &RenderConfig,
        world: &RenderWorldData,
        features: &mut FrameFeatures,
    ) -> Result<CompiledPipeline, PipelineBuildError> {
        build_forward_plus_pipeline(config, world, features)
    }
}

impl FrameTargets {
    /// Whether the picture is drawn at a size other than that of the display.
    #[must_use]
    pub fn scales(&self) -> bool {
        self.display_hdr != self.hdr
    }

    /// Puts `picture` in the place of the light of the scene, for the features after this one.
    /// The light at the size of the display follows where it is the same texture.
    pub fn replace_picture(&mut self, picture: TextureHandle) {
        if self.display_hdr == self.hdr {
            self.display_hdr = picture;
        }
        self.hdr = picture;
    }
}

fn build_forward_plus_pipeline(
    config: &RenderConfig,
    world: &RenderWorldData,
    features: &mut FrameFeatures,
) -> Result<CompiledPipeline, PipelineBuildError> {
    config.validate()?;

    let (width, height) = world.target_size;
    if width == 0 || height == 0 {
        return Err(PipelineBuildError::InvalidTargetSize(width, height));
    }

    features.update(config);
    let (mut frame, mut targets) = FrameBuilder::new(config, world, features.reads());
    for feature in features.in_order() {
        feature.build(&mut frame, &mut targets);
    }
    frame.finish(targets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::{Reads, RenderFeature};
    use crate::{
        Bloom, ContactShadows, Exposure, IndirectLight, LampShadows, Occlusion, QualityTier,
        Reflections, Smoothing, SunShadows, Transparent,
    };

    /// Every slot with the engine's version that does the most.
    fn everything() -> RenderConfig {
        let tier = QualityTier::Medium;
        RenderConfig {
            sun_shadows: SunShadows::of(tier),
            lamp_shadows: LampShadows::of(tier),
            indirect_light: IndirectLight::Probes,
            occlusion: Occlusion::ScreenSpace(tier.ssao_settings()),
            contact_shadows: ContactShadows::ScreenSpace(crate::ContactShadowSettings::default()),
            reflections: Reflections::ScreenSpace(tier.ssr_settings()),
            smoothing: Smoothing::Temporal,
            exposure: Exposure::Adapting(crate::AutoExposure::default()),
            bloom: Bloom::Glow(crate::BloomSettings::default()),
            ..RenderConfig::default()
        }
    }

    #[test]
    fn forward_plus_builder_compiles_minimal_graph() {
        let config = RenderConfig::default();
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
        };

        let pipeline = build_forward_plus_pipeline(&config, &world, &mut FrameFeatures::default())
            .expect("pipeline builds");

        // The air, the G-buffer, the sky, the light of the surfaces, transparent objects and
        // the tone mapping.
        assert_eq!(pipeline.graph.pass_count(), 6);
        assert_ne!(pipeline.resources.output, pipeline.resources.hdr);
        assert!(pipeline.resources.motion_vectors.is_none());
    }

    #[test]
    fn anti_aliasing_pass_exists_only_when_enabled() {
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
        };
        let mut config = RenderConfig::default();
        let without = build_forward_plus_pipeline(&config, &world, &mut FrameFeatures::default())
            .expect("pipeline builds");
        config.smoothing = Smoothing::Fast(crate::FxaaSettings::default());
        let with = build_forward_plus_pipeline(&config, &world, &mut FrameFeatures::default())
            .expect("pipeline builds");

        assert_eq!(with.graph.pass_count(), without.graph.pass_count() + 1);
        assert!(without.resources.ldr_output.is_none());
        assert!(with.resources.ldr_output.is_some());
    }

    #[test]
    fn temporal_anti_aliasing_gets_motion_vectors() {
        let mut config = RenderConfig::default();
        config.smoothing = Smoothing::Temporal;
        let world = RenderWorldData {
            frame_index: 0,
            target_size: (1280, 720),
            surface_format: wgpu::TextureFormat::Bgra8UnormSrgb,
        };

        let pipeline = build_forward_plus_pipeline(&config, &world, &mut FrameFeatures::default())
            .expect("pipeline builds");
        assert!(pipeline.resources.motion_vectors.is_some());
    }

    #[test]
    fn the_order_of_the_passes_follows_from_what_they_read_and_write() {
        let mut config = everything();
        config.output.scale = 0.5;
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };

        let pipeline = build_forward_plus_pipeline(&config, &world, &mut FrameFeatures::default())
            .expect("pipeline builds");
        let order: Vec<_> = pipeline.graph.execution_order().map(|p| p.name()).collect();

        let expected =
            "shadows local_shadows indirect_light air_volume gbuffer motion_vectors hiz_generate \
            ssao skybox opaque ssr transparent taa scale exposure bloom tonemap";
        assert_eq!(order.join(" "), expected);
    }

    #[test]
    fn a_pass_without_its_input_stops_the_frame_with_its_name() {
        let config = everything();
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };
        let (mut frame, mut targets) = FrameBuilder::new(&config, &world, Reads::NOTHING);
        let settings = crate::QualityTier::Medium.ssao_settings();
        let mut occlusion = <scene::ScreenSpaceOcclusion as frame::Version>::new(settings);

        occlusion.build(&mut frame, &mut targets);

        let error = frame.finish(targets).err();
        let error = error.expect("the frame is not put together");
        assert!(matches!(
            error,
            PipelineBuildError::MissingInput {
                pass: "ssao",
                input: "normals"
            }
        ));
    }

    #[test]
    fn the_pyramid_of_depth_is_made_only_when_a_feature_reads_it() {
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };
        let has_pyramid = |config: &RenderConfig| {
            let features = &mut FrameFeatures::default();
            let pipeline = build_forward_plus_pipeline(config, &world, features).expect("builds");
            let mut passes = pipeline.graph.execution_order().map(|pass| pass.name());
            passes.any(|name| name == "hiz_generate")
        };
        let mut config = RenderConfig::default();
        config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
        assert!(!has_pyramid(&config), "ambient occlusion does not read it");
        config.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
        assert!(has_pyramid(&config), "reflections read it");
    }

    #[test]
    fn only_the_chosen_debug_view_is_in_the_frame() {
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };
        let passes = |config: &RenderConfig| {
            let features = &mut FrameFeatures::default();
            let pipeline = build_forward_plus_pipeline(config, &world, features).expect("builds");
            let names = pipeline.graph.execution_order().map(|pass| pass.name());
            names.map(str::to_string).collect::<Vec<_>>()
        };
        let mut config = RenderConfig::default();
        assert!(!passes(&config).iter().any(|name| name.ends_with("_debug")));

        use crate::DebugVisualization::{Overdraw, Unlit, Wireframe};
        for (mode, expected) in [
            (Overdraw, "overdraw_debug"),
            (Unlit, "unlit_debug"),
            (Wireframe, "wireframe_debug"),
        ] {
            config.debug.mode = Some(mode);
            let debug: Vec<_> = passes(&config)
                .into_iter()
                .filter(|name| name.ends_with("_debug"))
                .collect();
            assert_eq!(debug, [expected]);
        }
    }

    /// The names of the passes of a frame, or why it is not put together.
    pub(super) fn passes_of(config: &RenderConfig) -> Result<Vec<String>, PipelineBuildError> {
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };
        let pipeline = build_forward_plus_pipeline(config, &world, &mut FrameFeatures::default())?;
        let names = pipeline.graph.execution_order().map(|pass| pass.name());
        Ok(names.map(str::to_string).collect())
    }

    /// The passes of a frame, and how many textures and buffers it declares.
    fn contents(config: &RenderConfig) -> (Vec<String>, usize, usize) {
        let world = RenderWorldData {
            target_size: (1280, 720),
            ..Default::default()
        };
        let features = &mut FrameFeatures::default();
        let pipeline = build_forward_plus_pipeline(config, &world, features).expect("builds");
        let graph = &pipeline.graph;
        let names = graph.execution_order().map(|pass| pass.name().to_string());
        let resources = graph.resource_allocations();
        let counts = (resources.texture_slots.len(), resources.buffer_slots.len());
        (names.collect(), counts.0, counts.1)
    }

    // REQ-RND-029, criterion 5: a version that is not chosen adds no pass, texture or buffer.
    // The pipelines belong to the passes; `frame_counts.rs` counts them.
    #[test]
    fn a_version_that_is_not_chosen_adds_nothing_to_the_frame() {
        type Change = fn(&mut RenderConfig);
        let slots: [(&str, Change, &[&str]); 10] = [
            ("sun", |c| c.sun_shadows = SunShadows::None, &["shadows"]),
            (
                "lamps",
                |c| c.lamp_shadows = LampShadows::None,
                &["local_shadows"],
            ),
            (
                "indirect",
                |c| c.indirect_light = IndirectLight::SkyOnly,
                &["indirect_light"],
            ),
            ("occlusion", |c| c.occlusion = Occlusion::None, &["ssao"]),
            ("contact", |c| c.contact_shadows = ContactShadows::None, &[]),
            (
                "reflections",
                |c| c.reflections = Reflections::SkyOnly,
                &["ssr"],
            ),
            (
                "transparent",
                |c| c.transparent = Transparent::None,
                &["transparent"],
            ),
            (
                "smoothing",
                |c| c.smoothing = Smoothing::None,
                &["motion_vectors", "taa"],
            ),
            ("exposure", |c| c.exposure = Exposure::Fixed, &["exposure"]),
            ("bloom", |c| c.bloom = Bloom::None, &["bloom"]),
        ];
        let (all, textures, buffers) = contents(&everything());
        for (slot, change, passes) in slots {
            let mut config = everything();
            change(&mut config);
            let (without, fewer_textures, fewer_buffers) = contents(&config);
            let gone: Vec<_> = all.iter().filter(|name| !without.contains(name)).collect();
            assert_eq!(gone, passes, "{slot}: the passes it removes");
            assert!(
                without.iter().all(|name| all.contains(name)),
                "{slot}: no other pass"
            );
            assert!(
                fewer_textures <= textures && fewer_buffers <= buffers,
                "{slot}"
            );
        }
    }
}
