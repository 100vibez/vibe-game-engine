//! The versions of the slots that reach into the surface, and what follows from the clear coat
//! (REQ-RND-152, ADR-0223).

use super::FrameFeatures;
use crate::pass::SurfaceParts;
use crate::pbr::SurfaceShader;
use crate::pipeline_config::RenderConfig;
use crate::sky_openness::Detail;
use crate::slots::{
    AerialPerspective, ClearCoat, ContactShadows, GroundLayers, IndirectLight, LampShadows,
    LightThrough, LitAir as LitAirChoice, Occlusion, SkyOpenness, SunShadows, Surface, WaterBed,
};
use crate::ssr::{Mirror, SsrSettings};
use crate::water::{MirroredDetail, WaterParts};
use crate::QualityTier;

impl FrameFeatures {
    /// Puts clear coats into the shader of surfaces from now on, and returns whether they were
    /// not there. A scene without a coated material does not pay for them.
    pub fn draw_coats(&mut self) -> bool {
        !std::mem::replace(&mut self.draws_coats, true)
    }

    /// The version of the clear coat, or none while no material has one.
    pub(super) fn clear_coat(&self, config: &RenderConfig) -> ClearCoat {
        if self.draws_coats {
            config.clear_coat
        } else {
            ClearCoat::None
        }
    }

    /// Puts the light through thin surfaces into the shader of surfaces from now on, and
    /// returns whether that changes the shader. A scene without a thin material does not pay
    /// for it, and a frame that passes no light has nothing to change: there the first thin
    /// material is only noted, for the day the choice changes (REQ-RND-154).
    pub fn draw_thin(&mut self, config: &RenderConfig) -> bool {
        let first = !std::mem::replace(&mut self.draws_thin, true);
        first && config.light_through != LightThrough::None
    }

    /// The version of the light through thin surfaces, or none while no material is thin.
    pub(super) fn light_through(&self, config: &RenderConfig) -> LightThrough {
        if self.draws_thin {
            config.light_through
        } else {
            LightThrough::None
        }
    }

    /// What the first half of the surface draws, if there is a surface. `deferred` says whether
    /// it is lit afterwards.
    pub(super) fn surface_parts(
        &self,
        config: &RenderConfig,
        deferred: Option<bool>,
    ) -> Option<SurfaceParts> {
        deferred.map(|deferred| SurfaceParts {
            deferred,
            coats: self.clear_coat(config) != ClearCoat::None,
            ground: match config.ground_layers {
                // The colour of the others comes from a pass that has no layers.
                GroundLayers::Near(settings) if deferred => Some(settings),
                _ => None,
            },
        })
    }

    /// How level water is drawn, if the scene has some and the frame draws surfaces.
    pub(super) fn water_parts(
        &self,
        config: &RenderConfig,
        deferred: Option<bool>,
        shader: SurfaceShader,
    ) -> Option<WaterParts> {
        let is_lit = config.debug.mode.is_none() && !config.debug.water_unlit;
        let has_depth = (self.water_with_bed).filter(|_| deferred.is_some() && is_lit)?;
        // Water without a bed is one of the solid surfaces in the depth that the rays of a lamp
        // start from and that the occlusion is measured on, so what they found holds for it, too.
        // Over a bed the depth is that of the bed: the water reads the maps, as glass does.
        let shader = SurfaceShader {
            ray_shadows: self.ray_shadows.is_some() && !has_depth,
            occlusion: shader.occlusion && !has_depth,
            ..shader
        };
        Some(WaterParts {
            shader,
            mirrored: MirroredDetail::of(config.water_reflection),
            has_depth,
            copies_bed: has_depth && config.water_bed == WaterBed::FromPicture,
            hides_rays: config.ssr_settings().is_some(),
            waves: self.water_has_wind.then_some(config.water_waves),
        })
    }

    /// The reflections on the screen, if they are chosen, and the layer that they serve.
    pub(super) fn screen_reflections(
        &self,
        config: &RenderConfig,
        deferred: Option<bool>,
    ) -> Option<(SsrSettings, Mirror)> {
        let mirror = match self.clear_coat(config) {
            ClearCoat::None => Mirror::Surface,
            _ if deferred != Some(true) => Mirror::Share,
            ClearCoat::SunAndSky => Mirror::UnderCoat,
            ClearCoat::Layer => Mirror::Coat,
        };
        Some((config.ssr_settings()?, mirror))
    }
}

/// The cells of the openness of the sky, when lit surfaces read them. The probes know themselves
/// what the sky reaches.
pub(super) fn open_sky(config: &RenderConfig) -> Option<QualityTier> {
    match config.sky_openness {
        SkyOpenness::Cells(tier) if config.indirect_light == IndirectLight::SkyOnly => {
            (config.surface != Surface::None).then_some(tier)
        }
        _ => None,
    }
}

/// The versions of the slots that the shader of surfaces contains.
pub(super) fn surface_shader(config: &RenderConfig) -> SurfaceShader {
    let sun_shadows = matches!(config.sun_shadows, SunShadows::Cascades(_));
    SurfaceShader {
        sun_shadows,
        lamp_shadows: matches!(config.lamp_shadows, LampShadows::SharedMaps { .. }),
        ray_shadows: false,
        // Contact shadows follow the sun.
        contact_shadows: sun_shadows
            && matches!(config.contact_shadows, ContactShadows::ScreenSpace(_)),
        // A version of the game delivers the same texture as the engine's.
        occlusion: config.occlusion != Occlusion::None,
        probes: config.indirect_light == IndirectLight::Probes,
        open_sky: open_sky(config).map(Detail::of),
        probe_volumes: false,
        volume_light: false,
        air: matches!(config.aerial_perspective, AerialPerspective::Volume(_)),
        lit_air: config.lit_air == LitAirChoice::Volume,
        reflection_probes: false,
        looks: false,
        clear_coat: ClearCoat::None,
        light_through: LightThrough::None,
    }
}
