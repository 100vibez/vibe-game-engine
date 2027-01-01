//! The settings of the slots of a frame: one for each job, with the engine's versions of it.
//!
//! "None" is a version like any other: it adds no pass and costs nothing. See the page
//! "Features and slots" (`docs/rendering/features.md`).

use crate::air_volume::AirVolumeSettings;
use crate::bloom::BloomSettings;
use crate::contact_shadows::ContactShadowSettings;
use crate::csm::CsmConfig;
use crate::fixed_view::FixedView;
use crate::fxaa::FxaaSettings;
use crate::game_feature::GameFeature;
use crate::local_exposure::LocalExposureSettings;
use crate::pipeline_config::{AutoExposure, QualityTier};
use crate::ssao::SsaoSettings;
use crate::ssr::SsrSettings;

/// How solid objects are drawn and lit. Transparent ones are always lit when they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Surface {
    /// Objects draw their materials first, and all of them are lit at once afterwards. It is
    /// much faster with detailed models, and needs a little more memory.
    #[default]
    Deferred,
    /// Objects are lit when they are drawn.
    Forward,
    /// Solid objects and the sky are not drawn. The picture starts with the colour
    /// [`RenderConfig::background`](crate::RenderConfig::background), and everything else of
    /// the frame is drawn over it.
    None,
}

/// The shadows of the sun.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SunShadows {
    /// Shadow maps in cascades, each farther from the camera and coarser.
    Cascades(CsmConfig),
    /// The sun lights everything it faces.
    #[default]
    None,
}

impl SunShadows {
    /// The cascades of a quality tier.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        Self::Cascades(tier.csm_config())
    }
}

/// The shadows of point and spot lights.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LampShadows {
    /// Shadow maps that all lamps share.
    SharedMaps {
        /// The size of the map of each lamp, in pixels.
        resolution: u32,
    },
    /// Lamps light everything they face.
    #[default]
    None,
}

impl LampShadows {
    /// The size of the maps of a quality tier.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        Self::SharedMaps {
            resolution: tier.local_shadow_resolution(),
        }
    }
}

/// Short shadows on the screen, where objects touch. They darken the light of the sun, so
/// they show only with [`SunShadows::Cascades`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ContactShadows {
    /// Rays marched over the picture towards the sun.
    ScreenSpace(ContactShadowSettings),
    /// None.
    #[default]
    None,
}

/// Light that passes through thin surfaces, such as leaves, to their far side (REQ-RND-154).
/// A thin surface is one whose material says so: see
/// [`ModelUniformPbr::set_light_through`](crate::ModelUniformPbr::set_light_through).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LightThrough {
    /// The sun, the other directional lights, the lamps and the light of the surroundings
    /// pass.
    All,
    /// The sun and the other directional lights pass, with the shadow of the sun. It reads
    /// no texture, and is written with the GPU of a phone in mind.
    Directional,
    /// None passes: a thin surface is lit like any other.
    #[default]
    None,
}

impl LightThrough {
    /// The version of a quality tier: the directional lights alone at
    /// [`QualityTier::Low`], and all light above it.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Low => Self::Directional,
            QualityTier::Medium | QualityTier::High | QualityTier::Ultra => Self::All,
        }
    }
}

/// Light that arrives from around a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum IndirectLight {
    /// Light from the sky as far as it reaches a place, and light that bounces, gathered in
    /// probes in a grid.
    Probes,
    /// The sky lights everything, indoors as well.
    #[default]
    SkyOnly,
}

/// How much of the sky each surface sees (REQ-RND-156). It is for [`IndirectLight::SkyOnly`]: the
/// probes know it themselves, and with them this is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkyOpenness {
    /// From a volume around the camera, whose cells are the narrower the higher the tier: 1 m and
    /// 4 m for `Low`, 0.5 m near the camera for `Medium`, and 0.25 m for `High` and `Ultra`.
    /// Threads make it while the game runs, about 50 ms for 4,096 cells.
    Cells(QualityTier),
    /// Every surface has the light of the whole sky, also under a roof.
    #[default]
    None,
}

/// Ambient occlusion: how open each pixel is to the light around it.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Occlusion {
    /// From the depth and normals on the screen. [`QualityTier::ssao_settings`] gives ready
    /// sets.
    ScreenSpace(SsaoSettings),
    /// A version of the game. It puts a texture at `targets.occlusion`, at the render size,
    /// with the open part of each pixel in red, as the engine's version does.
    Custom(GameFeature),
    /// Every pixel is open.
    #[default]
    None,
}

/// Reflections of the surroundings in smooth surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Reflections {
    /// From the picture itself, where it shows what is reflected, and from the sky where not.
    /// [`QualityTier::ssr_settings`] gives ready sets.
    ScreenSpace(SsrSettings),
    /// From the sky only.
    #[default]
    SkyOnly,
}

/// The clear layer over the colour of a material, such as the paint of a car
/// ([`Material::clearcoat`](crate::Material::clearcoat), REQ-RND-152). A frame without such a
/// material does not pay for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClearCoat {
    /// Every light has its highlight in the layer, and the layer mirrors the sky, the reflection
    /// probes and, with deferred lighting, what [`Reflections::ScreenSpace`] finds.
    Layer,
    /// Only the sun has a highlight in the layer, and the layer mirrors the sky and the
    /// reflection probes. Lamps light the surface under it alone.
    SunAndSky,
    /// Materials are drawn without the layer.
    #[default]
    None,
}

impl ClearCoat {
    /// The version of a quality tier: the lowest has the sun and the sky alone.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Low => Self::SunAndSky,
            QualityTier::Medium | QualityTier::High | QualityTier::Ultra => Self::Layer,
        }
    }
}

/// What [`LevelWater`](crate::LevelWater) mirrors (REQ-RND-163).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum WaterReflection {
    /// A view of the scene of its own, from below the surface.
    #[default]
    MirroredView,
    /// The same with less in it: things in coarser levels of detail (REQ-RND-155), and no small
    /// things that send out no light.
    CoarseMirroredView,
    /// The sky and the reflection probes, as every other surface does, without drawing the scene
    /// again.
    SkyAndProbes,
}

impl WaterReflection {
    /// The version of a quality tier: a view of its own for [`QualityTier::Ultra`] alone. It
    /// draws the scene a second time. In a wide valley without its ground that cost an RTX 2080
    /// SUPER about 1 ms, and the processor 0.7 ms to record.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Low | QualityTier::Medium | QualityTier::High => Self::SkyAndProbes,
            QualityTier::Ultra => Self::MirroredView,
        }
    }
}

/// The layers of scanned ground of a material near the camera, in place of its baked maps
/// (REQ-RND-167). Only surfaces that are lit afterwards have them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GroundLayers {
    /// The baked maps everywhere.
    None,
    /// The layers near the camera.
    Near(GroundLayerSettings),
}

/// How much is drawn of layers of ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundLayerSettings {
    /// How far from the camera they end, in metres. They fade into the baked maps over the last
    /// quarter of it.
    pub reach: f32,
    /// The most layers that a pixel mixes: 2 for the strongest two, or 4.
    pub mixed: u32,
}

impl GroundLayerSettings {
    /// The constants of the shader that draws them.
    pub(crate) fn constants(self) -> [(&'static str, f64); 2] {
        [
            ("ground_reach", f64::from(self.reach)),
            ("ground_mixed", f64::from(self.mixed)),
        ]
    }
}

impl Default for GroundLayers {
    /// Those of [`QualityTier::High`].
    fn default() -> Self {
        Self::of(QualityTier::High)
    }
}

impl GroundLayers {
    /// The version of a quality tier: none at [`QualityTier::Low`], the two strongest layers of a
    /// pixel at [`QualityTier::Medium`], and all four above it.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        let (reach, mixed) = match tier {
            QualityTier::Low => return Self::None,
            QualityTier::Medium => (40.0, 2),
            QualityTier::High | QualityTier::Ultra => (80.0, 4),
        };
        Self::Near(GroundLayerSettings { reach, mixed })
    }
}

/// How the bed is seen through level water with a depth ([`WaterDepth`](crate::WaterDepth)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum WaterBed {
    /// The water is blended over the bed. The bed fades evenly, with one share for all colours,
    /// and what stands in the water has the depth of the bed around it. No copy of the picture.
    Blended,
    /// The water reads the bed from a copy of the picture. The bed loses each colour by itself,
    /// red first in most water, moves with the ripples, and what stands in the water has its own
    /// depth.
    #[default]
    FromPicture,
}

impl WaterBed {
    /// The version of a quality tier: the copy from [`QualityTier::Medium`] on.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Low => Self::Blended,
            QualityTier::Medium | QualityTier::High | QualityTier::Ultra => Self::FromPicture,
        }
    }
}

/// How many waves are drawn of those that a wind makes on level water
/// ([`WaterWind`](crate::WaterWind)). The wind stays the same: what is not drawn makes the water
/// rough.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum WaterWaves {
    /// For the weakest hardware.
    Four,
    Eight,
    #[default]
    Twelve,
    Sixteen,
}

impl WaterWaves {
    /// The version of a quality tier.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        match tier {
            QualityTier::Low => Self::Four,
            QualityTier::Medium => Self::Eight,
            QualityTier::High => Self::Twelve,
            QualityTier::Ultra => Self::Sixteen,
        }
    }

    /// How many there are.
    #[must_use]
    pub fn count(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Eight => 8,
            Self::Twelve => 12,
            Self::Sixteen => 16,
        }
    }

    /// How many times a pixel looks into the mirrored picture. With few looks a thing on the
    /// bank stands in the water more than once.
    pub(crate) fn looks(self) -> usize {
        match self {
            Self::Four => 6,
            Self::Eight => 8,
            Self::Twelve => 10,
            Self::Sixteen => 16,
        }
    }
}

/// Which level of detail of a model is drawn, for models that have more than one (REQ-RND-155).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum MeshLevels {
    /// The finest, whatever its size.
    #[default]
    Finest,
    /// The one that fits the size of the object on the screen.
    BySize(MeshLevelSettings),
}

impl MeshLevels {
    /// The version of a quality tier.
    #[must_use]
    pub fn of(tier: QualityTier) -> Self {
        let (nearer, change_seconds) = match tier {
            QualityTier::Low => (2.0, 0.0),
            QualityTier::Medium => (1.4, 0.25),
            QualityTier::High => (1.0, 0.25),
            QualityTier::Ultra => (0.7, 0.25),
        };
        Self::BySize(MeshLevelSettings {
            nearer,
            change_seconds,
        })
    }

    /// The same without a change-over.
    #[must_use]
    pub fn at_once(self) -> Self {
        match self {
            Self::Finest => self,
            Self::BySize(settings) => Self::BySize(MeshLevelSettings {
                change_seconds: 0.0,
                ..settings
            }),
        }
    }
}

/// How [`MeshLevels::BySize`] chooses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshLevelSettings {
    /// Multiplies the sizes at which the levels of a model change: 2 changes at half of the
    /// distance.
    pub nearer: f32,
    /// How long one level gives way to the next where the camera sees it, in seconds. With 0 it
    /// changes from one frame to the next.
    pub change_seconds: f32,
}

/// Objects that show what is behind them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Transparent {
    /// Sorted from back to front and blended.
    #[default]
    SortedBlended,
    /// Not drawn.
    None,
}

/// The air between the camera and the surfaces: the haze that far surfaces fade into.
///
/// It is the air of the sky without a picture, lit by the same sun. With a picture of the
/// sky, or without a sun, surfaces are seen as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AerialPerspective {
    /// A volume fitted to the view, filled in every frame and read by every lit surface
    /// (Hillaire 2020, section 5.4).
    Volume(AirVolumeSettings),
    /// Surfaces are seen as they are, at any distance.
    None,
}

impl Default for AerialPerspective {
    /// The volume: the sky without a picture is drawn with its air, so the surfaces are too.
    fn default() -> Self {
        Self::Volume(AirVolumeSettings::default())
    }
}

/// The light that fog scatters on its way: the cones of lamps and the shadows of the sun in the
/// air. Only fog that is lit and [`Exponential`](crate::FogMode::Exponential) scatters light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LitAir {
    /// A volume of the view with finer parts close to lamps, filled in every frame and read by
    /// surfaces, transparent objects, sprites, texts and the sky.
    Volume,
    /// Lamps do not light the fog, and the light of the sun reaches all of it.
    #[default]
    None,
}

/// How edges are smoothed, and how the picture reaches the size of the display.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Smoothing {
    /// Each frame is mixed with the ones before it.
    Temporal,
    /// In the finished picture (FXAA).
    Fast(FxaaSettings),
    /// Not at all.
    #[default]
    None,
    /// The picture is drawn at a fixed size and shown by a whole factor, with borders around
    /// it. Each of its pixels is a square of the same size on the screen.
    FixedView(FixedView),
}

/// How bright the picture is made.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Exposure {
    /// Follows the brightness of the picture, as an eye does.
    Adapting(AutoExposure),
    /// Only the exposure in stops of the output.
    #[default]
    Fixed,
}

/// An exposure of their own for the parts of the picture that are far brighter than the
/// rest, such as a daylit window seen from a room (ADR-0125).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LocalExposure {
    /// The bright regions, found in a bilateral grid of the brightness, are made darker;
    /// the detail in them stays.
    BilateralGrid(LocalExposureSettings),
    /// One exposure for the whole picture.
    #[default]
    None,
}

/// A glow around bright parts of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Bloom {
    /// Blurred copies of the bright parts, added to the picture.
    Glow(BloomSettings),
    /// None.
    #[default]
    None,
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-167, criterion 5
    #[test]
    fn req_rnd_167_the_levels_of_quality_of_ground_layers() {
        let near = |reach, mixed| GroundLayers::Near(GroundLayerSettings { reach, mixed });
        assert_eq!(GroundLayers::of(QualityTier::Low), GroundLayers::None);
        assert_eq!(GroundLayers::of(QualityTier::Medium), near(40.0, 2));
        assert_eq!(GroundLayers::of(QualityTier::High), near(80.0, 4));
        assert_eq!(GroundLayers::of(QualityTier::Ultra), near(80.0, 4));
        assert_eq!(GroundLayers::default(), near(80.0, 4));
    }
}
