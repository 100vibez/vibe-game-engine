//! Runtime pipeline configuration for the render graph.
//!
//! This module defines the public configuration used to build and rebuild
//! the render graph at runtime. Configuration changes are validated and can
//! trigger graph recompilation.

use thiserror::Error;

use crate::csm::CsmConfig;
use crate::game_feature::Added;
use crate::rounding::Dithering;
use crate::slots::{
    AerialPerspective, Bloom, ClearCoat, ContactShadows, Exposure, IndirectLight, LampShadows,
    LightThrough, LitAir, LocalExposure, MeshLevels, Occlusion, Reflections, SkyOpenness,
    Smoothing, SunShadows, Surface, Transparent, WaterBed, WaterReflection, WaterWaves,
};
use crate::ssao::SsaoSettings;
use crate::ssr::SsrSettings;

/// The curve that turns the light of the picture into colours for the display.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum Tonemapping {
    /// No curve: light above 1 is cut off.
    #[default]
    None,
    /// Reinhard.
    Reinhard,
    /// ACES, as films use it.
    ACES,
    /// Filmic, with a shoulder and a toe.
    Filmic,
    /// `AgX`, which keeps bright colours from turning to another hue.
    AgX,
}

/// How edges are smoothed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum AntiAliasingMode {
    /// Not at all.
    Off,
    /// In the finished picture.
    #[default]
    FXAA,
    /// By mixing each frame with the ones before it.
    TAA,
}

/// A picture that shows a part of the renderer's work in place of the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DebugVisualization {
    /// Base colours without lighting (REQ-RND-082).
    Unlit,
    /// Visible triangle edges over the base colours (REQ-RND-083).
    Wireframe,
    /// The distance of each pixel.
    Depth,
    /// One level of the depth pyramid.
    HiZ,
    /// Which shadow cascade covers each pixel.
    ShadowCascades,
    /// The shadow maps of the sun.
    ShadowAtlas,
    /// How often each pixel is drawn.
    Overdraw,
}

impl DebugVisualization {
    /// Whether it draws the materials of surfaces with shaders of its own.
    #[must_use]
    pub fn material(self) -> bool {
        matches!(self, Self::Unlit | Self::Wireframe)
    }
}

/// Quality tiers for major features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityTier {
    Low,
    Medium,
    High,
    Ultra,
}

impl QualityTier {
    /// Returns the cascaded shadow map settings for this tier.
    #[must_use]
    pub fn csm_config(self) -> CsmConfig {
        match self {
            Self::Low => CsmConfig::low(),
            Self::Medium => CsmConfig::medium(),
            Self::High => CsmConfig::high(),
            Self::Ultra => CsmConfig::ultra(),
        }
    }
}

impl QualityTier {
    /// Returns the size of each point and spot light shadow map for this tier.
    #[must_use]
    pub fn local_shadow_resolution(self) -> u32 {
        match self {
            Self::Low => 512,
            Self::Medium | Self::High => 1024,
            Self::Ultra => 2048,
        }
    }

    /// Returns the settings of reflections on the screen for this tier.
    #[must_use]
    pub fn ssr_settings(self) -> SsrSettings {
        match self {
            Self::Low => SsrSettings::low(),
            Self::Medium => SsrSettings::medium(),
            Self::High => SsrSettings::high(),
            Self::Ultra => SsrSettings::ultra(),
        }
    }

    /// Returns the ambient occlusion settings for this tier.
    #[must_use]
    pub fn ssao_settings(self) -> SsaoSettings {
        match self {
            Self::Low => SsaoSettings::low_quality(),
            Self::Medium => SsaoSettings::medium_quality(),
            Self::High | Self::Ultra => SsaoSettings::high_quality(),
        }
    }
}

impl Default for QualityTier {
    fn default() -> Self {
        Self::High
    }
}

/// Output settings for the renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputSettings {
    /// The size that is drawn, as a part of the size of the window: below 1 the picture is
    /// drawn smaller and scaled up with a linear filter. It has to be 1 with
    /// [`Smoothing::FixedView`], which has a size of its own.
    pub scale: f32,
    pub depth_format: wgpu::TextureFormat,
    /// Exposure in stops. Each step doubles the brightness. With [`Exposure::Adapting`], it is
    /// added to the one that was found.
    pub exposure: f32,
    /// The noise before the picture is rounded to the steps of its target (REQ-RND-108). A
    /// scene can choose another ([`SceneFilm::dithering`](crate::SceneFilm)).
    pub dithering: Dithering,
    /// How much the picture is sharpened before the noise and the rounding, from 0, not at
    /// all, to 1 (REQ-RND-135). A scene can have its own
    /// ([`SceneFilm::sharpness`](crate::SceneFilm)).
    pub sharpness: f32,
}

/// How the exposure follows the brightness of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoExposure {
    /// Smallest exposure in stops, for bright pictures.
    pub lowest: f32,
    /// Largest exposure in stops, for dark pictures. Dark places stay dark if it is small.
    pub highest: f32,
    /// How fast the eye gets used to more light. At 1, two thirds of the way take a second,
    /// and at 2 half as long.
    pub speed_to_bright: f32,
    /// How fast the eye gets used to the dark.
    pub speed_to_dark: f32,
}

impl Default for AutoExposure {
    fn default() -> Self {
        Self {
            lowest: -8.0,
            highest: 4.0,
            speed_to_bright: 3.0,
            speed_to_dark: 1.0,
        }
    }
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            scale: 1.0,
            depth_format: wgpu::TextureFormat::Depth32Float,
            exposure: 0.0,
            dithering: Dithering::default(),
            sharpness: 0.0,
        }
    }
}

/// The configuration of the renderer: one setting for each slot of the frame, and the output.
///
/// Each slot holds one of the engine's versions of its job, with the settings of that version.
/// [`RenderConfig::default`] is the frame that a game gets without saying anything.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderConfig {
    /// The shadows of the sun.
    pub sun_shadows: SunShadows,
    /// The shadows of point and spot lights.
    pub lamp_shadows: LampShadows,
    /// Optional ray queries for a sized lamp. The backend is selected at device creation.
    /// If this setting is absent, use only the ordinary lamp shadow technique.
    pub ray_shadows: Option<crate::rays::RayPreference>,
    /// Sample budget and filtering of sized-lamp visibility.
    pub ray_shadow_denoiser: crate::rays::RayShadowDenoiser,
    /// Light that arrives from around a place.
    pub indirect_light: IndirectLight,
    /// How much of the sky each surface sees.
    pub sky_openness: SkyOpenness,
    /// How solid objects are drawn and lit.
    pub surface: Surface,
    /// The colour behind everything in a frame without a surface ([`Surface::None`]). With the
    /// others, the sky is there.
    ///
    /// Red, green and blue as a picture file stores them and colour pickers show them (sRGB),
    /// not linear as the colours of materials and lights: `[0x1d, 0x2b, 0x53]` is the colour
    /// `#1d2b53` on the screen, when nothing after it changes the picture, as in
    /// [`RenderConfig::for_2d`].
    pub background: [u8; 3],
    /// Ambient occlusion.
    pub occlusion: Occlusion,
    /// Short shadows where objects touch.
    pub contact_shadows: ContactShadows,
    /// Reflections in smooth surfaces.
    pub reflections: Reflections,
    /// The clear layer over materials that have one.
    pub clear_coat: ClearCoat,
    /// What level water mirrors.
    pub water_reflection: WaterReflection,
    /// How the bed is seen through level water with a depth.
    pub water_bed: WaterBed,
    /// How many waves are drawn of those that a [`WaterWind`](crate::WaterWind) makes.
    pub water_waves: WaterWaves,
    /// Light that passes through thin surfaces to their far side.
    pub light_through: LightThrough,
    /// Which level of detail is drawn of models that have more than one.
    pub mesh_levels: MeshLevels,
    /// How finely ground from a grid of heights is drawn (REQ-RND-162). `None` draws none.
    pub terrain: Option<crate::terrain::Detail>,
    /// Objects that show what is behind them.
    pub transparent: Transparent,
    /// The air between the camera and the surfaces.
    pub aerial_perspective: AerialPerspective,
    /// The light of lamps and of the sun in the fog.
    pub lit_air: LitAir,
    /// How edges are smoothed.
    pub smoothing: Smoothing,
    /// Whether things thinner than a pixel keep their light under [`Smoothing::Temporal`] in the
    /// frames whose samples miss them. They are calm then, and follow changed light later: turn
    /// it off for strobes and flashes of a single frame. A [`SceneSmoothing`](crate::SceneSmoothing)
    /// takes its place.
    pub keep_thin_things: bool,
    /// How bright the picture is made.
    pub exposure: Exposure,
    /// An exposure of their own for parts far brighter than the rest.
    pub local_exposure: LocalExposure,
    /// A glow around bright parts.
    pub bloom: Bloom,
    /// The curve that turns the light of the picture into colours for the display.
    pub tonemapping: Tonemapping,
    pub output: OutputSettings,
    pub debug: DebugSettings,
    /// The features of the game, each at its point of the frame.
    pub added: Vec<Added>,
}

impl Default for RenderConfig {
    /// The default frame: solid objects lit afterwards, transparent objects, the air in front
    /// of them, the clear coats of materials, light through thin surfaces, and ACES. Every other
    /// slot is "none", "sky only" or "fixed".
    fn default() -> Self {
        Self {
            sun_shadows: SunShadows::None,
            lamp_shadows: LampShadows::None,
            ray_shadows: None,
            ray_shadow_denoiser: Default::default(),
            indirect_light: IndirectLight::SkyOnly,
            sky_openness: SkyOpenness::None,
            surface: Surface::Deferred,
            background: [0; 3],
            occlusion: Occlusion::None,
            contact_shadows: ContactShadows::None,
            reflections: Reflections::SkyOnly,
            clear_coat: ClearCoat::Layer,
            water_reflection: WaterReflection::MirroredView,
            water_bed: WaterBed::FromPicture,
            water_waves: WaterWaves::Twelve,
            light_through: LightThrough::All,
            mesh_levels: MeshLevels::of(QualityTier::High),
            terrain: Some(crate::terrain::Detail::of(QualityTier::High)),
            transparent: Transparent::SortedBlended,
            aerial_perspective: AerialPerspective::default(),
            lit_air: LitAir::None,
            smoothing: Smoothing::None,
            keep_thin_things: true,
            exposure: Exposure::Fixed,
            local_exposure: LocalExposure::None,
            bloom: Bloom::None,
            tonemapping: Tonemapping::ACES,
            output: OutputSettings::default(),
            debug: DebugSettings::default(),
            added: Vec::new(),
        }
    }
}

/// Debugging configuration for pipeline build.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugSettings {
    pub mode: Option<DebugVisualization>,
    pub hiz_mip: u32,
    pub ssr_debug_mode: u32,
    /// Replaces the sky by one that is equally bright in all directions, for
    /// checking the light model. 0 gives no light from the sky. The background
    /// is black.
    pub uniform_sky: Option<f32>,
    /// Shows what only casts a shadow (REQ-RND-157), in one colour, so that an author finds
    /// it. The viewport of an editor sets it; a game never does.
    pub shadow_only_shown: bool,
    /// Leaves out the pass that lights level water, so that its pixels show what the passes
    /// before it left there. None of these may light them (REQ-RND-093, criterion 6). For this look
    /// the reflections have to be [`crate::Reflections::SkyOnly`]: the pass that is left out also
    /// marks the water for the reflections on the screen, which come later and could light it.
    pub water_unlit: bool,
}

impl Default for DebugSettings {
    fn default() -> Self {
        Self {
            mode: None,
            hiz_mip: 0,
            ssr_debug_mode: 0,
            uniform_sky: None,
            shadow_only_shown: false,
            water_unlit: false,
        }
    }
}

/// Validation errors for pipeline configuration.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConfigError {
    #[error("output scale must be > 0")]
    InvalidOutputScale,
    /// A fixed view without a width or a height.
    #[error("`Smoothing::FixedView` needs a width and a height of at least 1 pixel")]
    EmptyFixedView,
    /// An output scale beside a fixed view, which has a size of its own.
    #[error("`output.scale` has to be 1 with `Smoothing::FixedView`, which has a size of its own")]
    ScaleWithFixedView,
    /// A setting whose job is done on the surfaces of solid objects, in a frame without them.
    #[error(
        "`{setting}` needs the surfaces of solid objects, and `surface` is `Surface::None`: \
         choose `{without}`, or another surface"
    )]
    NeedsSurface {
        /// The field of [`RenderConfig`].
        setting: &'static str,
        /// The version of it that a frame without a surface can have.
        without: &'static str,
    },
}

impl RenderConfig {
    /// The frame of a 2D game: no solid objects, no transparent ones, no sky, no air, no light,
    /// no tone mapping and no noise before the rounding.
    ///
    /// A colour that is drawn over [`RenderConfig::background`] reaches the screen as it is
    /// stored in its picture. That is why this frame has no [`Dithering`]: the noise moves
    /// a colour that is exactly on a step, and the pictures of a 2D game hold only such
    /// colours. Smoothing, bloom and the features of the game can be chosen as in
    /// every frame.
    ///
    /// ```
    /// use vibe_renderer::RenderConfig;
    ///
    /// let mut config = RenderConfig::for_2d();
    /// config.background = [0x1d, 0x2b, 0x53];
    /// ```
    #[must_use]
    pub fn for_2d() -> Self {
        Self {
            surface: Surface::None,
            transparent: Transparent::None,
            aerial_perspective: AerialPerspective::None,
            tonemapping: Tonemapping::None,
            output: OutputSettings {
                dithering: Dithering::Off,
                ..OutputSettings::default()
            },
            ..Self::default()
        }
    }

    /// The settings of reflections on the screen, if they are chosen, with what follows from
    /// the rest of the configuration.
    #[must_use]
    pub fn ssr_settings(&self) -> Option<SsrSettings> {
        let Reflections::ScreenSpace(mut settings) = self.reflections else {
            return None;
        };
        settings.debug_mode = self.debug.ssr_debug_mode;
        settings.jitter_enabled = self.smoothing == Smoothing::Temporal;
        Some(settings)
    }

    /// Whether the reflections of the screen leave out the materials that ask for it.
    #[must_use]
    pub fn leaves_materials_out(&self) -> bool {
        matches!(self.reflections, Reflections::ScreenSpace(settings) if !settings.every_material)
    }

    /// How edges are smoothed, as the passes name it.
    #[must_use]
    pub fn anti_aliasing(&self) -> AntiAliasingMode {
        match self.smoothing {
            Smoothing::Temporal => AntiAliasingMode::TAA,
            Smoothing::Fast(_) => AntiAliasingMode::FXAA,
            Smoothing::None | Smoothing::FixedView(_) => AntiAliasingMode::Off,
        }
    }

    /// The size in pixels at which the picture is drawn for a window of `window` pixels: that
    /// of [`Smoothing::FixedView`], or the window's scaled by [`OutputSettings::scale`]. At
    /// least one pixel in each direction.
    ///
    /// ```
    /// use vibe_renderer::{FixedView, RenderConfig, Smoothing};
    ///
    /// let mut config = RenderConfig::for_2d();
    /// config.output.scale = 0.5;
    /// assert_eq!(config.render_size((1280, 720)), (640, 360));
    /// config.output.scale = 1.0;
    /// config.smoothing = Smoothing::FixedView(FixedView::new(320, 180));
    /// assert_eq!(config.render_size((1280, 720)), (320, 180));
    /// ```
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn render_size(&self, (width, height): (u32, u32)) -> (u32, u32) {
        if let Smoothing::FixedView(view) = self.smoothing {
            return (view.width.max(1), view.height.max(1));
        }
        let scale = self.output.scale.max(0.0);
        let scaled = |side: u32| ((side as f32) * scale).round().max(1.0) as u32;
        (scaled(width), scaled(height))
    }

    /// Validates the configuration for internal consistency.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.output.scale <= 0.0 {
            return Err(ConfigError::InvalidOutputScale);
        }
        if let Smoothing::FixedView(view) = self.smoothing {
            if view.width == 0 || view.height == 0 {
                return Err(ConfigError::EmptyFixedView);
            }
            if self.output.scale != 1.0 {
                return Err(ConfigError::ScaleWithFixedView);
            }
        }
        if self.surface == Surface::None {
            self.validate_without_surface()?;
        }

        Ok(())
    }

    /// Finds a setting that works on the surfaces of solid objects.
    fn validate_without_surface(&self) -> Result<(), ConfigError> {
        let chosen = [
            (
                self.occlusion != Occlusion::None,
                ("occlusion", "Occlusion::None"),
            ),
            (
                self.contact_shadows != ContactShadows::None,
                ("contact_shadows", "ContactShadows::None"),
            ),
            (
                self.reflections != Reflections::SkyOnly,
                ("reflections", "Reflections::SkyOnly"),
            ),
        ];
        match chosen.into_iter().find(|(is_chosen, _)| *is_chosen) {
            Some((_, (setting, without))) => Err(ConfigError::NeedsSurface { setting, without }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
