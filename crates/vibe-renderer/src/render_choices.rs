//! The render settings of a project, as a file holds them: a choice for each slot of the
//! frame, which the engine turns into a [`RenderConfig`] (REQ-RND-052, ADR-0045).

use serde::{Deserialize, Serialize};

use crate::bloom::BloomSettings;
use crate::contact_shadows::ContactShadowSettings;
use crate::fxaa::FxaaSettings;
use crate::local_exposure::LocalExposureSettings;
use crate::pipeline_config::{AutoExposure, QualityTier, RenderConfig, Tonemapping};
use crate::rounding::Dithering;
use crate::slots::{
    AerialPerspective, Bloom, ClearCoat, ContactShadows, Exposure, GroundLayers, IndirectLight,
    LampShadows, LightThrough, LitAir, LocalExposure, MeshLevels, Occlusion, Reflections,
    SkyOpenness, Smoothing, SunShadows, Surface, Transparent, WaterBed, WaterReflection,
    WaterWaves,
};

/// How much of an effect is drawn: not at all, or with the ready set of a quality tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Quality {
    /// The effect is not drawn.
    #[default]
    Off,
    /// [`QualityTier::Low`].
    Low,
    /// [`QualityTier::Medium`].
    Medium,
    /// [`QualityTier::High`].
    High,
    /// [`QualityTier::Ultra`].
    Ultra,
}

impl Quality {
    /// Every quality, from none to the highest.
    pub const ALL: [Self; 5] = [Self::Off, Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// The tier of the quality, or `None` for [`Quality::Off`].
    #[must_use]
    pub fn tier(self) -> Option<QualityTier> {
        match self {
            Self::Off => None,
            Self::Low => Some(QualityTier::Low),
            Self::Medium => Some(QualityTier::Medium),
            Self::High => Some(QualityTier::High),
            Self::Ultra => Some(QualityTier::Ultra),
        }
    }
}

/// How edges are smoothed: the version of [`Smoothing`], with its default settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SmoothingChoice {
    /// [`Smoothing::None`].
    #[default]
    Off,
    /// [`Smoothing::Fast`].
    Fast,
    /// [`Smoothing::Temporal`].
    Temporal,
}

/// How bright the picture is made: the version of [`Exposure`], with its default settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExposureChoice {
    /// [`Exposure::Fixed`]: the exposure of the camera.
    #[default]
    Fixed,
    /// [`Exposure::Adapting`].
    Adapting,
}

/// The render settings of a project: one choice for each slot of the frame.
///
/// A file of the project holds them (`Config/Rendering.json`, ADR-0045). A field that the
/// file leaves out has the value of [`RenderChoices::default`], which is the frame of
/// [`RenderConfig::default`]. A field that is not known is an error.
///
/// ```
/// use vibe_renderer::{Quality, RenderChoices, RenderConfig};
///
/// let choices: RenderChoices = serde_json::from_str(r#"{ "sun_shadows": "High" }"#)?;
/// assert_eq!(choices.sun_shadows, Quality::High);
/// assert_eq!(RenderChoices::default().config(), RenderConfig::default());
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderChoices {
    /// How solid objects are drawn and lit.
    pub surface: Surface,
    /// The colour behind everything when there is no surface, as
    /// [`RenderConfig::background`] has it.
    pub background: [u8; 3],
    /// The shadows of the sun.
    pub sun_shadows: Quality,
    /// The shadows of point and spot lights.
    pub lamp_shadows: Quality,
    /// Optional checked ray shadows for a sized lamp; absent by default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ray_shadows: Option<crate::rays::RayPreference>,
    /// Light that arrives from around a place.
    pub indirect_light: IndirectLight,
    /// How finely each surface knows the part of the sky that it sees. Only with
    /// [`IndirectLight::SkyOnly`]. Off gives every surface the light of the whole sky, also
    /// indoors.
    ///
    /// Keep it off in a game with a cabin that is driven. The inside of a thing that moves is not
    /// darkened yet, and its light jumps when the thing starts and stops. From `High` on it is not
    /// for driving above 30 m/s until #1676: the picture waits for the cells there.
    pub sky_openness: Quality,
    /// Ambient occlusion on the screen.
    pub ambient_occlusion: Quality,
    /// Short shadows where objects touch.
    pub contact_shadows: bool,
    /// Reflections on the screen. Off leaves the reflections of the sky.
    pub reflections: Quality,
    /// The clear layer over materials that have one, such as the paint of a car. `Low` has the
    /// sun and the sky in it alone, and every quality above has all lights and reflections.
    pub clear_coat: Quality,
    /// What level water mirrors. With `SkyAndProbes` the scene is not drawn again for it, and the
    /// bank and what stands in the water are not mirrored, unless a reflection probe holds them.
    pub water_reflection: WaterReflection,
    /// How the bed is seen through level water with a depth: `FromPicture`, or `Blended` for the
    /// weakest hardware.
    pub water_bed: WaterBed,
    /// The layers of scanned ground of materials near the camera, for those that have some. `Off`
    /// and `Low` have the baked maps alone, and `Medium` two layers on a pixel, up to 40 m.
    pub ground_layers: Quality,
    /// How many waves are drawn on level water that has a wind: `Four` for the weakest hardware.
    pub water_waves: WaterWaves,
    /// Light that passes through thin surfaces, such as leaves. `Low` has the sun and the
    /// other directional lights, and every quality above also the lamps and the light of the
    /// surroundings.
    pub light_through: Quality,
    /// How soon models with levels of detail change to coarser ones: `Off` draws the finest
    /// always, `Low` changes at half of the distance of `High`, from one frame to the next.
    pub mesh_levels: Quality,
    /// Objects that show what is behind them.
    pub transparent: Transparent,
    /// The air between the camera and the surfaces, as a volume of its default size.
    pub aerial_perspective: bool,
    /// The light of lamps and the shadows of the sun in the fog.
    pub lit_air: bool,
    /// How edges are smoothed.
    pub smoothing: SmoothingChoice,
    /// Whether things thinner than a pixel stay calm under temporal smoothing
    /// ([`RenderConfig::keep_thin_things`]).
    pub keep_thin_things: bool,
    /// How bright the picture is made.
    pub exposure: ExposureChoice,
    /// An exposure of their own for parts far brighter than the rest, such as a daylit
    /// window seen from a room.
    pub local_exposure: bool,
    /// A glow around bright parts.
    pub bloom: bool,
    /// The curve that turns the light of the picture into colours for the display.
    pub tonemapping: Tonemapping,
    /// The noise before the picture is rounded to the steps of its target, which takes the
    /// bands out of colours that change slowly (REQ-RND-108).
    pub dithering: Dithering,
    /// How much the picture is sharpened, from 0, not at all, to 1 (REQ-RND-135). Temporal
    /// smoothing takes about a third of the finest detail; 0.5 brings most of it back. Above
    /// 0.75 edges get bright and dark rims.
    pub sharpness: f32,
}

impl Default for RenderChoices {
    /// The frame of [`RenderConfig::default`].
    fn default() -> Self {
        Self {
            surface: Surface::Deferred,
            background: [0; 3],
            sun_shadows: Quality::Off,
            lamp_shadows: Quality::Off,
            ray_shadows: None,
            indirect_light: IndirectLight::SkyOnly,
            sky_openness: Quality::Off,
            ambient_occlusion: Quality::Off,
            contact_shadows: false,
            reflections: Quality::Off,
            clear_coat: Quality::High,
            water_reflection: WaterReflection::MirroredView,
            water_bed: WaterBed::FromPicture,
            ground_layers: Quality::High,
            water_waves: WaterWaves::Twelve,
            light_through: Quality::High,
            mesh_levels: Quality::High,
            transparent: Transparent::SortedBlended,
            aerial_perspective: true,
            lit_air: false,
            smoothing: SmoothingChoice::Off,
            keep_thin_things: true,
            exposure: ExposureChoice::Fixed,
            local_exposure: false,
            bloom: false,
            tonemapping: Tonemapping::ACES,
            dithering: Dithering::default(),
            sharpness: 0.0,
        }
    }
}

impl RenderChoices {
    /// The choices that a new project starts with: shadows of the high tier, light that
    /// bounces in probes, ambient occlusion and reflections of the medium tier, contact
    /// shadows, local exposure, bloom and temporal smoothing.
    #[must_use]
    pub fn for_new_project() -> Self {
        Self {
            sun_shadows: Quality::High,
            lamp_shadows: Quality::High,
            indirect_light: IndirectLight::Probes,
            ambient_occlusion: Quality::Medium,
            contact_shadows: true,
            reflections: Quality::Medium,
            smoothing: SmoothingChoice::Temporal,
            local_exposure: true,
            bloom: true,
            ..Self::default()
        }
    }

    /// The configuration of these choices, with the default of everything else.
    #[must_use]
    pub fn config(&self) -> RenderConfig {
        let mut config = RenderConfig::default();
        self.apply_to(&mut config);
        config
    }

    /// Puts these choices into the slots of `config`. The game's features
    /// ([`RenderConfig::added`]), the rest of the output and the debug settings stay as they
    /// are.
    pub fn apply_to(&self, config: &mut RenderConfig) {
        config.surface = self.surface;
        config.background = self.background;
        config.sun_shadows = self
            .sun_shadows
            .tier()
            .map_or(SunShadows::None, SunShadows::of);
        config.lamp_shadows = self
            .lamp_shadows
            .tier()
            .map_or(LampShadows::None, LampShadows::of);
        config.ray_shadows = self.ray_shadows;
        config.indirect_light = self.indirect_light;
        config.sky_openness =
            (self.sky_openness.tier()).map_or(SkyOpenness::None, SkyOpenness::Cells);
        config.occlusion = self
            .ambient_occlusion
            .tier()
            .map_or(Occlusion::None, |tier| {
                Occlusion::ScreenSpace(tier.ssao_settings())
            });
        config.contact_shadows = if self.contact_shadows {
            ContactShadows::ScreenSpace(ContactShadowSettings::default())
        } else {
            ContactShadows::None
        };
        self.apply_reflections(config);
        let through = self.light_through.tier();
        config.light_through = through.map_or(LightThrough::None, LightThrough::of);
        let mesh_levels = self.mesh_levels.tier();
        config.mesh_levels = mesh_levels.map_or(MeshLevels::Finest, MeshLevels::of);
        config.transparent = self.transparent;
        config.aerial_perspective = if self.aerial_perspective {
            AerialPerspective::default()
        } else {
            AerialPerspective::None
        };
        config.lit_air = if self.lit_air {
            LitAir::Volume
        } else {
            LitAir::None
        };
        self.apply_post_processing(config);
    }

    /// Puts the choices of what surfaces mirror into `config`.
    fn apply_reflections(&self, config: &mut RenderConfig) {
        config.reflections = self
            .reflections
            .tier()
            .map_or(Reflections::SkyOnly, |tier| {
                Reflections::ScreenSpace(tier.ssr_settings())
            });
        config.clear_coat = self
            .clear_coat
            .tier()
            .map_or(ClearCoat::None, ClearCoat::of);
        config.water_reflection = self.water_reflection;
        config.water_bed = self.water_bed;
        let ground = self.ground_layers.tier();
        config.ground_layers = ground.map_or(GroundLayers::None, GroundLayers::of);
        config.water_waves = self.water_waves;
    }

    /// Puts the choices from smoothing to the noise before the rounding into `config`.
    fn apply_post_processing(&self, config: &mut RenderConfig) {
        config.smoothing = match self.smoothing {
            SmoothingChoice::Off => Smoothing::None,
            SmoothingChoice::Fast => Smoothing::Fast(FxaaSettings::default()),
            SmoothingChoice::Temporal => Smoothing::Temporal,
        };
        config.keep_thin_things = self.keep_thin_things;
        config.exposure = match self.exposure {
            ExposureChoice::Fixed => Exposure::Fixed,
            ExposureChoice::Adapting => Exposure::Adapting(AutoExposure::default()),
        };
        config.local_exposure = if self.local_exposure {
            LocalExposure::BilateralGrid(LocalExposureSettings::default())
        } else {
            LocalExposure::None
        };
        config.bloom = if self.bloom {
            Bloom::Glow(BloomSettings::default())
        } else {
            Bloom::None
        };
        config.tonemapping = self.tonemapping;
        config.output.dithering = self.dithering;
        config.output.sharpness = self.sharpness;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssao::SsaoSettings;

    // REQ-RND-052, criterion 2
    #[test]
    fn req_rnd_052_the_default_choices_are_the_default_frame() {
        assert_eq!(RenderChoices::default().config(), RenderConfig::default());
        let empty: RenderChoices = serde_json::from_str("{}").expect("an empty file is read");
        assert_eq!(empty, RenderChoices::default());
    }

    // REQ-RND-052, criterion 2
    #[test]
    fn req_rnd_052_a_choice_gives_the_ready_set_of_its_tier() {
        let config = RenderChoices::for_new_project().config();
        let expected = RenderConfig {
            sun_shadows: SunShadows::of(QualityTier::High),
            lamp_shadows: LampShadows::of(QualityTier::High),
            indirect_light: IndirectLight::Probes,
            occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
            contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
            reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
            light_through: LightThrough::All,
            local_exposure: LocalExposure::BilateralGrid(LocalExposureSettings::default()),
            bloom: Bloom::Glow(BloomSettings::default()),
            smoothing: Smoothing::Temporal,
            ..Default::default()
        };
        assert_eq!(config, expected);
    }

    // REQ-RND-052, criterion 1
    #[test]
    fn req_rnd_052_the_choices_are_written_and_read_by_their_names() {
        let choices = RenderChoices::for_new_project();
        let text = serde_json::to_string_pretty(&choices).expect("written");
        assert!(text.contains(r#""sun_shadows": "High""#), "{text}");
        assert!(text.contains(r#""indirect_light": "Probes""#), "{text}");
        assert!(text.contains(r#""smoothing": "Temporal""#), "{text}");
        let read: RenderChoices = serde_json::from_str(&text).expect("read");
        assert_eq!(read, choices);
    }

    // REQ-RND-052, criterion 1
    #[test]
    fn req_rnd_052_a_field_or_a_word_that_is_not_known_is_refused() {
        let field = serde_json::from_str::<RenderChoices>(r#"{ "sun_shadow": "High" }"#);
        assert!(field
            .expect_err("unknown")
            .to_string()
            .contains("sun_shadow"));
        let word = serde_json::from_str::<RenderChoices>(r#"{ "sun_shadows": "Highest" }"#);
        assert!(word.expect_err("unknown").to_string().contains("Highest"));
    }

    // REQ-RND-152, criterion 7
    #[test]
    fn req_rnd_163_a_project_chooses_the_mirror_and_the_bed_of_its_water_apart() {
        let file = r#"{ "water_reflection": "MirroredView", "water_bed": "Blended" }"#;
        let choices: RenderChoices = serde_json::from_str(file).expect("a file is read");
        let config = choices.config();
        assert_eq!(config.water_reflection, WaterReflection::MirroredView);
        assert_eq!(config.water_bed, WaterBed::Blended);
        let file = r#"{ "water_reflection": "SkyAndProbes" }"#;
        let choices: RenderChoices = serde_json::from_str(file).expect("a file is read");
        let config = choices.config();
        assert_eq!(config.water_reflection, WaterReflection::SkyAndProbes);
        assert_eq!(config.water_bed, WaterBed::FromPicture);
    }

    // REQ-RND-167, criterion 5
    #[test]
    fn req_rnd_167_a_project_chooses_the_layers_of_ground() {
        let of = |file| serde_json::from_str::<RenderChoices>(file).expect("a file is read");
        let low = of(r#"{ "ground_layers": "Low" }"#).config();
        let medium = of(r#"{ "ground_layers": "Medium" }"#).config();
        assert_eq!(low.ground_layers, GroundLayers::None);
        assert_eq!(medium.ground_layers, GroundLayers::of(QualityTier::Medium));
    }

    #[test]
    fn req_rnd_163_the_levels_of_quality_of_water() {
        let of = |tier| (WaterBed::of(tier), WaterReflection::of(tier));
        let sky = WaterReflection::SkyAndProbes;
        let mirror = WaterReflection::MirroredView;
        assert_eq!(of(QualityTier::Low), (WaterBed::Blended, sky));
        assert_eq!(of(QualityTier::Medium), (WaterBed::FromPicture, sky));
        assert_eq!(of(QualityTier::High), (WaterBed::FromPicture, sky));
        assert_eq!(of(QualityTier::Ultra), (WaterBed::FromPicture, mirror));
    }

    #[test]
    fn req_rnd_164_a_project_chooses_how_many_waves_its_water_has() {
        let read = |file: &str| -> WaterWaves {
            let choices: RenderChoices = serde_json::from_str(file).expect("a file is read");
            choices.config().water_waves
        };
        assert_eq!(read("{}"), WaterWaves::Twelve);
        assert_eq!(read(r#"{ "water_waves": "Four" }"#), WaterWaves::Four);
        let count = |tier| WaterWaves::of(tier).count();
        assert_eq!((count(QualityTier::Low), count(QualityTier::High)), (4, 12));
    }

    #[test]
    fn req_rnd_152_the_clear_coat_is_a_choice_with_two_forms() {
        let read = |text: &str| -> RenderChoices {
            serde_json::from_str(text).expect("the choice is read")
        };
        let form = |text: &str| read(text).config().clear_coat;
        // A file from before the choice was there.
        assert_eq!(form("{}"), ClearCoat::Layer);
        assert_eq!(form(r#"{ "clear_coat": "High" }"#), ClearCoat::Layer);
        assert_eq!(form(r#"{ "clear_coat": "Medium" }"#), ClearCoat::Layer);
        assert_eq!(form(r#"{ "clear_coat": "Low" }"#), ClearCoat::SunAndSky);
        assert_eq!(form(r#"{ "clear_coat": "Off" }"#), ClearCoat::None);
    }

    // REQ-RND-154, criterion 7
    #[test]
    fn req_rnd_154_light_through_thin_surfaces_is_a_choice_with_two_forms() {
        let read = |text: &str| -> RenderChoices {
            serde_json::from_str(text).expect("the choice is read")
        };
        let form = |text: &str| read(text).config().light_through;
        // A file from before the choice was there.
        assert_eq!(form("{}"), LightThrough::All);
        assert_eq!(form(r#"{ "light_through": "Ultra" }"#), LightThrough::All);
        assert_eq!(form(r#"{ "light_through": "Medium" }"#), LightThrough::All);
        assert_eq!(
            form(r#"{ "light_through": "Low" }"#),
            LightThrough::Directional
        );
        assert_eq!(form(r#"{ "light_through": "Off" }"#), LightThrough::None);
    }

    // REQ-RND-055, criterion 4
    #[test]
    fn req_rnd_055_the_air_is_a_choice_that_is_on_by_default() {
        let on = RenderChoices::default().config();
        assert_eq!(on.aerial_perspective, AerialPerspective::default());
        assert!(matches!(
            on.aerial_perspective,
            AerialPerspective::Volume(_)
        ));
        let off: RenderChoices =
            serde_json::from_str(r#"{ "aerial_perspective": false }"#).expect("the choice is read");
        assert_eq!(off.config().aerial_perspective, AerialPerspective::None);
    }

    // REQ-RND-021, criterion 12
    #[test]
    fn req_rnd_021_a_project_can_let_go_of_thin_things() {
        // A file from before the choice was there.
        let old: RenderChoices =
            serde_json::from_str(r#"{ "smoothing": "Temporal" }"#).expect("the file is read");
        assert!(old.config().keep_thin_things);
        let off: RenderChoices =
            serde_json::from_str(r#"{ "keep_thin_things": false }"#).expect("the choice is read");
        assert!(!off.config().keep_thin_things);
    }

    // REQ-RND-075, criterion 5
    #[test]
    fn req_rnd_075_local_exposure_is_a_choice_of_new_projects() {
        assert_eq!(RenderConfig::default().local_exposure, LocalExposure::None);
        let read: RenderChoices =
            serde_json::from_str(r#"{ "local_exposure": true }"#).expect("the choice is read");
        assert_eq!(
            read.config().local_exposure,
            LocalExposure::BilateralGrid(LocalExposureSettings::default())
        );
        assert!(RenderChoices::for_new_project().local_exposure);
    }

    // REQ-RND-052, criterion 3
    #[test]
    fn req_rnd_052_what_the_choices_do_not_describe_stays() {
        let mut config = RenderConfig::default();
        config.output.exposure = 1.5;
        config.debug.hiz_mip = 2;
        config.occlusion = Occlusion::ScreenSpace(SsaoSettings::default());
        RenderChoices::default().apply_to(&mut config);
        assert_eq!(config.output.exposure, 1.5);
        assert_eq!(config.debug.hiz_mip, 2);
        assert_eq!(config.occlusion, Occlusion::None);
    }
}
