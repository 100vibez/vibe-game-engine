//! The features of a frame, and the one place that turns the configuration into them.

use super::air::AirVolume;
use super::background::Background;
use super::compute::FromDepth;
use super::debug::DebugViews;
use super::frame::Version;
use super::indirect_light::Probes;
use super::lens::Lens;
use super::lit_air::LitAir;
use super::local::LocalContrast;
use super::open_sky::OpenSky;
use super::post::{AdaptingExposure, FastSmoothing, Glow, SmoothingAndScale, ToDisplay, ToneCurve};
use super::ray_shadows::RayLampShadows;
use super::scene::{
    Cascades, ReflectionProbes, ScreenSpaceContactShadows, ScreenSpaceOcclusion,
    ScreenSpaceReflections, SharedLampMaps, SortedBlended, SurfaceDepth, SurfaceLight,
    SurfaceSettings,
};
use super::sprites::SpritesInWorld;
use super::text::WorldTexts;
use super::volume_light::VolumeLight;
use crate::bloom::SceneBloom;
use crate::feature::{Reads, RenderFeature};
use crate::film::{FilmParts, Grain};
use crate::game_feature::{Added, GameFeature, Point};
use crate::grading::SceneGrade;
use crate::pass::LitAirReads;
use crate::pbr::SurfaceShader;
use crate::pipeline_config::RenderConfig;
use crate::slots::{
    AerialPerspective, Bloom, ContactShadows, Exposure, IndirectLight, LampShadows,
    LitAir as LitAirChoice, LocalExposure, Occlusion, Smoothing, SunShadows, Surface, Transparent,
};

mod post;
mod surface;

use surface::surface_shader;

/// What the scene and its camera ask of the picture. A change puts the frame together again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneLook {
    /// The bloom of the scene, if it asks for one.
    pub bloom: Option<SceneBloom>,
    /// The colour grading of the scene, if it has one.
    pub grade: Option<SceneGrade>,
    /// Whether the camera has a lens. Its numbers are in the resources of each frame.
    pub lens: bool,
    /// Which parts of the film the scene has. Their numbers are in the resources of each frame.
    pub film: FilmParts,
}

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
    /// How much of the sky each surface sees, without probes.
    open_sky: Option<OpenSky>,
    /// The reflection probes, from [`Self::draw_reflection_probes`] on.
    reflection_probes: Option<ReflectionProbes>,
    draws_reflection_probes: bool,
    /// Whether surfaces read volumes of probes, from [`Self::read_probe_volumes`] on.
    reads_probe_volumes: bool,
    /// The light of the probes at each pixel, which the deferred lighting reads when surfaces
    /// read volumes.
    volume_light: Option<VolumeLight>,
    /// The air between the camera and the surfaces, when a lit surface reads it.
    air: Option<AirVolume>,
    /// The light in the air, for everything that is seen through it.
    lit_air: Option<LitAir>,
    /// In the place of the surface, when no solid objects are drawn.
    background: Option<Background>,
    surface_depth: Option<SurfaceDepth>,
    from_depth: Option<FromDepth>,
    ray_shadows: Option<RayLampShadows>,
    occlusion: Option<ScreenSpaceOcclusion>,
    game_occlusion: Option<GameFeature>,
    contact_shadows: Option<ScreenSpaceContactShadows>,
    surface_light: Option<SurfaceLight>,
    reflections: Option<ScreenSpaceReflections>,
    /// The level water of the scene, if there is some, and whether its bed is seen.
    water_with_bed: Option<bool>,
    /// Whether a wind makes its ripples.
    water_has_wind: bool,
    has_looks: bool,
    /// Whether a material has a clear coat, from [`Self::draw_coats`] on.
    draws_coats: bool,
    /// Whether a material is thin, from [`Self::draw_thin`] on.
    draws_thin: bool,
    water: Option<super::water::WaterMirror>,
    transparent: Option<SortedBlended>,
    /// The sprites, from [`Self::draw_sprites`] on.
    sprites: Option<SpritesInWorld>,
    /// The texts in the world, when [`Self::draws_world_text`].
    world_text: Option<WorldTexts>,
    draws_world_text: bool,
    lens: Option<Lens>,
    smoothing: Option<SmoothingAndScale>,
    exposure: Option<AdaptingExposure>,
    local_exposure: Option<LocalContrast>,
    bloom: Option<Glow>,
    scene_look: SceneLook,
    material_views: Option<DebugViews>,
    debug_views: Option<DebugViews>,
    tonemapping: Option<ToneCurve>,
    fast_smoothing: Option<FastSmoothing>,
    to_display: Option<ToDisplay>,
    /// The film grain, kept while the scene has it.
    grain: Option<Grain>,
    /// The features of the game, each at its point.
    added: Vec<Added>,
}

impl FrameFeatures {
    /// Changes how the graph draws level water. Returns whether to rebuild it.
    pub fn set_water(&mut self, water: Option<&crate::WaterBody>) -> bool {
        let new = water.map(|water| water.depth.is_some());
        let wind = water.is_some_and(|water| water.wind.is_some());
        let had_wind = std::mem::replace(&mut self.water_has_wind, wind);
        std::mem::replace(&mut self.water_with_bed, new) != new || had_wind != wind
    }

    /// Changes whether surfaces read looks (ADR-0218). Returns whether to rebuild the graph.
    pub fn set_looks(&mut self, present: bool) -> bool {
        std::mem::replace(&mut self.has_looks, present) != present
    }

    /// Changes how the picture of the scene looks. Returns whether to rebuild the graph.
    pub fn set_scene_look(&mut self, look: SceneLook) -> bool {
        std::mem::replace(&mut self.scene_look, look) != look
    }

    /// Puts the pass for sprites into the frames that are put together from now on, and returns
    /// whether it was not there. A game without a sprite does not pay for it.
    pub fn draw_sprites(&mut self) -> bool {
        let first = self.sprites.is_none();
        self.sprites.get_or_insert_default();
        first
    }

    /// Puts the pass for reflection probes into the frames that are put together from now on,
    /// and the reading of probes into the shader of surfaces, and returns whether they were not
    /// there. A scene without a probe does not pay for them (ADR-0095).
    pub fn draw_reflection_probes(&mut self) -> bool {
        !std::mem::replace(&mut self.draws_reflection_probes, true)
    }

    /// Puts the reading of volumes of probes into the shader of surfaces, and returns whether
    /// it was not there. A scene without a volume does not pay for it (ADR-0119).
    pub fn read_probe_volumes(&mut self) -> bool {
        !std::mem::replace(&mut self.reads_probe_volumes, true)
    }

    /// Whether the scene is so large that it has probes at the surfaces around the camera, which
    /// surfaces read together with the volumes ([`Self::read_probe_volumes`], ADR-0191).
    #[must_use]
    pub fn has_surface_probes(&self) -> bool {
        self.indirect_light
            .as_ref()
            .is_some_and(Probes::at_surfaces)
    }

    /// Puts the pass for texts in the world into the frames that are put together from now on,
    /// and returns whether it was not there. A game without such a text does not pay for it.
    pub fn draw_world_text(&mut self) -> bool {
        !std::mem::replace(&mut self.draws_world_text, true)
    }

    /// Whether the light that bounces is still measured, or the openness of the sky, so that a
    /// picture of a still scene can still change (ADR-0045).
    #[must_use]
    pub fn measures_light(&self) -> bool {
        let made = self.open_sky.as_ref().and_then(OpenSky::rests);
        made == Some(false) || self.indirect_light.as_ref().is_some_and(Probes::measure)
    }

    /// Whether the film grain for another height of the picture is still being made, so that a
    /// picture of a still scene can still change (ADR-0180).
    #[must_use]
    pub fn makes_grain(&self) -> bool {
        self.grain.as_ref().is_some_and(Grain::is_making)
    }

    /// Whether the probes rest: they have measured the light of the scene as it is, and no
    /// scene for their rays is being prepared or held back. `None` without probes, or before
    /// their first frame, so that a missing pass is not taken for rest.
    #[must_use]
    pub fn probes_rest(&self) -> Option<bool> {
        self.indirect_light.as_ref().and_then(Probes::rests)
    }

    /// Says whether nobody sees the pictures from now on, because a scene is prepared behind
    /// another picture. The probes then measure many more in a frame, which costs
    /// the GPU more and is over sooner. Without probes it does nothing.
    pub fn draw_unseen(&self, on: bool) {
        if let Some(probes) = &self.indirect_light {
            probes.draw_unseen(on);
        }
    }

    /// How often each probe has measured the scene as it is now: `u32::MAX` once they rest, 0
    /// while a newer scene for their rays is being prepared. `None` without probes.
    #[must_use]
    pub fn probe_rounds(&self) -> Option<u32> {
        self.indirect_light.as_ref().and_then(Probes::rounds)
    }

    /// Holds back the scenes of the rays of the probes that have been prepared, so that a
    /// test can make a change while the scene of an earlier one waits; `false` lets them in
    /// again. The first scene is prepared in its frame and is not held. Without probes it
    /// does nothing.
    pub fn hold_probe_scenes(&self, on: bool) {
        if let Some(probes) = &self.indirect_light {
            probes.hold(on);
        }
    }

    /// Chooses the features of `config`. A feature that stays chosen is kept with what it
    /// made and measured, and gets the settings of now; one that is no longer chosen is
    /// dropped, since it would miss what changes until it is chosen again.
    pub fn update(&mut self, config: &RenderConfig) {
        let material = config.debug.mode.filter(|mode| mode.material());
        set(&mut self.material_views, material);
        set(
            &mut self.debug_views,
            config.debug.mode.filter(|mode| !mode.material()),
        );
        let mut plain;
        let config = if material.is_some() {
            plain = config.clone();
            plain.exposure = Exposure::Fixed;
            plain.local_exposure = LocalExposure::None;
            plain.bloom = Bloom::None;
            plain.tonemapping = crate::pipeline_config::Tonemapping::None;
            plain.output.exposure = 0.0;
            if !matches!(plain.smoothing, Smoothing::FixedView(_)) {
                plain.smoothing = Smoothing::None;
            }
            &plain
        } else {
            config
        };
        self.update_scene(config);
        self.update_post(config);
    }

    /// The features from the shadows to the transparent objects.
    fn update_scene(&mut self, config: &RenderConfig) {
        // Whether the surface is lit after it was drawn, if there is one.
        let deferred = match config.surface {
            Surface::Deferred => Some(true),
            Surface::Forward => Some(false),
            Surface::None => None,
        };
        let sun = match config.sun_shadows {
            SunShadows::Cascades(cascades) => Some(cascades),
            SunShadows::None => None,
        };
        set(&mut self.sun_shadows, sun);
        self.update_lamp_shadows(config, deferred);
        let probes = config.indirect_light == IndirectLight::Probes;
        set(&mut self.indirect_light, probes.then_some(()));
        set(&mut self.open_sky, surface::open_sky(config));
        let background = deferred.is_none().then_some(config.background);
        set(&mut self.background, background);
        let depth = self.surface_parts(config, deferred);
        set(&mut self.surface_depth, depth);
        set(&mut self.from_depth, Some(()));
        let (screen_space, game) = match &config.occlusion {
            Occlusion::ScreenSpace(settings) => (Some(settings.clone()), None),
            Occlusion::Custom(feature) => (None, Some(feature.clone())),
            Occlusion::None => (None, None),
        };
        set(&mut self.occlusion, screen_space);
        self.game_occlusion = game;
        let contact = matches!(config.contact_shadows, ContactShadows::ScreenSpace(_));
        set(
            &mut self.contact_shadows,
            (sun.is_some() && contact).then_some(()),
        );
        let shader = self.update_surface_light(config, deferred);
        let reflections = self.screen_reflections(config, deferred);
        set(&mut self.reflections, reflections);
        let water = self.water_parts(config, deferred, shader);
        set(&mut self.water, water);
        let transparent = config.transparent == Transparent::SortedBlended;
        // The occlusion belongs to the surfaces behind transparent objects.
        let blended = SurfaceShader {
            occlusion: false,
            ..shader
        };
        set(&mut self.transparent, transparent.then_some(blended));
        let world_text = self
            .draws_world_text
            .then_some((blended, self.has_lens(config)));
        set(&mut self.world_text, world_text);
        self.update_air(config);
    }

    fn update_lamp_shadows(&mut self, config: &RenderConfig, deferred: Option<bool>) {
        set(
            &mut self.lamp_shadows,
            match config.lamp_shadows {
                LampShadows::SharedMaps { resolution } => Some(resolution),
                LampShadows::None => None,
            },
        );
        let ray_shadows =
            deferred == Some(true) && config.ray_shadows.is_some() && self.lamp_shadows.is_some();
        set(
            &mut self.ray_shadows,
            ray_shadows.then_some(config.ray_shadow_denoiser),
        );
    }

    /// The lighting of solid surfaces, and the pass before it that reads the probes of a scene
    /// with volumes for deferred lighting (ADR-0119). Returns the shader of the other surfaces.
    fn update_surface_light(
        &mut self,
        config: &RenderConfig,
        deferred: Option<bool>,
    ) -> SurfaceShader {
        let shader = self.update_reflection_probes(config, deferred.is_some());
        let screen = deferred == Some(true) && shader.probe_volumes;
        set(&mut self.volume_light, screen.then_some(()));
        let solid = SurfaceShader {
            volume_light: screen,
            ray_shadows: self.ray_shadows.is_some(),
            ..shader
        };
        let settings = deferred.map(|deferred| SurfaceSettings {
            deferred,
            shader: solid,
        });
        set(&mut self.surface_light, settings);
        shader
    }

    /// The reflection probes, when a scene has had one and solid surfaces are drawn, and the
    /// shader of surfaces, which reads them then. Probes are drawn with the shader of solid
    /// surfaces, and read by every lit one.
    fn update_reflection_probes(&mut self, config: &RenderConfig, solid: bool) -> SurfaceShader {
        let probes = self.draws_reflection_probes && solid;
        let base = surface_shader(config);
        let shader = SurfaceShader {
            looks: self.has_looks,
            clear_coat: self.clear_coat(config),
            light_through: self.light_through(config),
            reflection_probes: probes,
            probe_volumes: base.probes && self.reads_probe_volumes,
            ..base
        };
        let settings = probes.then_some((shader, config.probe_detail));
        set(&mut self.reflection_probes, settings);
        shader
    }

    /// The air between the camera and the surfaces, when a lit surface reads it.
    fn update_air(&mut self, config: &RenderConfig) {
        let air = match config.aerial_perspective {
            AerialPerspective::Volume(settings) => Some(settings),
            AerialPerspective::None => None,
        };
        let lit = self.surface_light.is_some() || self.transparent.is_some();
        let read = lit || self.world_text.is_some();
        set(&mut self.air, air.filter(|_| read));
        let reads = LitAirReads {
            sun: self.sun_shadows.is_some(),
            lamps: self.lamp_shadows.is_some(),
            probes: self.indirect_light.is_some(),
            depth: self.surface_depth.is_some(),
        };
        let lit_air = config.lit_air == LitAirChoice::Volume;
        set(&mut self.lit_air, lit_air.then_some(reads));
    }

    /// The chosen features, in the order in which they add their passes.
    pub(crate) fn in_order(&mut self) -> Vec<&mut dyn RenderFeature> {
        let [after_solid, before_tone_mapping, after_tone_mapping] = at_points(&mut self.added);
        let mut order: Vec<_> = [
            chosen(&mut self.sun_shadows),
            chosen(&mut self.lamp_shadows),
            chosen(&mut self.indirect_light),
            chosen(&mut self.open_sky),
            chosen(&mut self.reflection_probes),
            chosen(&mut self.air),
            chosen(&mut self.background),
            chosen(&mut self.surface_depth),
            chosen(&mut self.lit_air),
            chosen(&mut self.from_depth),
            chosen(&mut self.ray_shadows),
            chosen(&mut self.occlusion),
            chosen(&mut self.game_occlusion),
            chosen(&mut self.contact_shadows),
            chosen(&mut self.volume_light),
            chosen(&mut self.surface_light),
            // It lights itself, so whatever reads the solid surfaces comes after it.
            chosen(&mut self.water),
        ]
        .into_iter()
        .flatten()
        .collect();
        order.extend(after_solid);
        let see_through = [
            chosen(&mut self.reflections),
            chosen(&mut self.transparent),
            chosen(&mut self.material_views),
        ];
        order.extend(see_through.into_iter().flatten());
        let (sprites, texts) = (chosen(&mut self.sprites), chosen(&mut self.world_text));
        // Sprites have no distance that the lens could read, so they come after it.
        let over = match chosen(&mut self.lens) {
            Some(lens) => [texts, Some(lens), sprites],
            None => [sprites, texts, None],
        };
        order.extend(over.into_iter().flatten());
        order.extend(before_tone_mapping);
        let post = [
            chosen(&mut self.smoothing),
            chosen(&mut self.exposure),
            chosen(&mut self.local_exposure),
            chosen(&mut self.bloom),
            chosen(&mut self.debug_views),
            chosen(&mut self.tonemapping),
        ];
        order.extend(post.into_iter().flatten());
        order.extend(after_tone_mapping);
        order.extend(chosen(&mut self.fast_smoothing));
        order.extend(chosen(&mut self.to_display));
        order
    }

    /// What the chosen features read that is made only on request. Without a surface nothing
    /// can make normals, so that a feature that needs them says so.
    pub(crate) fn reads(&mut self) -> Reads {
        let features = self.in_order();
        let reads = features
            .iter()
            .fold(Reads::NOTHING, |reads, feature| reads.and(feature.reads()));
        Reads {
            normals: reads.normals && self.surface_depth.is_some(),
            ..reads
        }
    }

    /// Whether a chosen feature of the engine shows the sky or is lit by it.
    #[must_use]
    pub fn reads_sky(&self) -> bool {
        self.surface_light.is_some()
            || self.indirect_light.is_some()
            || self.transparent.is_some()
            || self.world_text.is_some()
    }
}

/// The feature of a slot: kept and told `settings` while its version stays chosen, made when
/// it is chosen anew, and dropped when it is not chosen.
fn set<V: Version>(feature: &mut Option<V>, settings: Option<V::Settings>) {
    match (settings, feature.as_mut()) {
        (None, _) => *feature = None,
        (Some(settings), Some(kept)) => kept.configure(settings),
        (Some(settings), None) => *feature = Some(V::new(settings)),
    }
}

/// The features of the game at each point, in the order of the configuration.
fn at_points(added: &mut [Added]) -> [Vec<&mut dyn RenderFeature>; 3] {
    let mut points: [Vec<&mut dyn RenderFeature>; 3] = Default::default();
    for added in added {
        let index = match added.point {
            Point::AfterSolid => 0,
            Point::BeforeToneMapping => 1,
            Point::AfterToneMapping => 2,
        };
        points[index].push(&mut added.feature);
    }
    points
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
mod tests;
