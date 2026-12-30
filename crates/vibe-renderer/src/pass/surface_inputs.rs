//! What the chosen versions of the slots give the shader of surfaces: groups 3 and 6.
//!
//! A version that is not chosen is not asked for, and has no binding. A version that is
//! chosen and has not delivered stops the pass with the name of what is missing.

use std::sync::Arc;

use wgpu::{BindGroup, BindGroupLayout, Buffer, Sampler, TextureView};

use crate::gi::ProbeResources;
use crate::pbr::{fog_bind_group, shadow_bind_group, FrameEffects, ShadowInputs, SurfaceShader};
use crate::reflection_probes::Reflections;

use super::frame_buffers::SceneBuffers;
use super::kept_bind_groups::KeptBindGroups;
use super::node::{NodeError, PassResources};

/// The samplers that the versions read with.
pub(crate) struct SurfaceSamplers<'a> {
    /// Compares depths in the shadow maps of the sun and of lamps.
    pub shadow: &'a Sampler,
    /// Reads the pictures of the probes.
    pub probes: &'a Sampler,
}

/// The layouts of groups 3 and 6, made from the same `SurfaceShader`.
pub(crate) struct SurfaceLayouts<'a> {
    pub shadows: &'a BindGroupLayout,
    pub effects: &'a BindGroupLayout,
}

/// What the frame has made for the chosen versions.
struct Delivered {
    hiz: Option<Arc<TextureView>>,
    sun_maps: Option<Arc<TextureView>>,
    cascades: Option<Arc<Buffer>>,
    lamp_maps: Option<Arc<TextureView>>,
    lamp_matrices: Option<Arc<Buffer>>,
    ray_shadows: Option<Arc<Buffer>>,
    occlusion: Option<Arc<TextureView>>,
    volume_light: Option<Arc<Buffer>>,
    probes: Option<ProbeResources>,
    air: Option<(Arc<TextureView>, Arc<Sampler>)>,
    lit_air: Option<super::LitAirOutput>,
    open_sky: Option<super::OpenSkyOutput>,
    reflections: Option<Reflections>,
}

/// The value of a chosen version, or `None` for one that is not chosen.
fn chosen<'a, T>(
    chosen: bool,
    value: Option<&'a T>,
    name: &str,
) -> Result<Option<&'a T>, NodeError> {
    if !chosen {
        return Ok(None);
    }
    value
        .map(Some)
        .ok_or_else(|| NodeError::MissingResource(name.into()))
}

/// The texture of ambient occlusion, which either version puts at `targets.occlusion`, when
/// the shader reads it.
fn occlusion(
    resources: &PassResources,
    chosen: bool,
) -> Result<Option<Arc<TextureView>>, NodeError> {
    let handles = resources.targets.handles.as_ref().filter(|_| chosen);
    let handle = handles.and_then(|handles| handles.occlusion);
    handle.map(|handle| resources.texture(handle)).transpose()
}

impl Delivered {
    /// What the frame has made so far, and the texture of ambient occlusion if `shader`
    /// reads it.
    fn of(resources: &PassResources, shader: SurfaceShader) -> Result<Self, NodeError> {
        let outputs = resources.outputs.borrow();
        Ok(Self {
            hiz: resources.targets.hiz_pyramid.clone(),
            sun_maps: outputs.shadow_maps.clone(),
            cascades: outputs.cascades.clone(),
            lamp_maps: outputs.lamp_shadow_maps.clone(),
            lamp_matrices: outputs.lamp_shadows.clone(),
            ray_shadows: outputs.ray_shadows.clone(),
            occlusion: occlusion(resources, shader.occlusion)?,
            volume_light: outputs.volume_light.clone(),
            probes: outputs.probes.clone(),
            air: outputs.air.clone(),
            lit_air: outputs.lit_air.clone(),
            open_sky: outputs.open_sky.clone(),
            reflections: outputs.reflections.clone(),
        })
    }
}

/// The light of the probes at each pixel, when `shader` reads it in place of the probes.
fn volume_light(shader: SurfaceShader, made: &Delivered) -> Result<Option<&Buffer>, NodeError> {
    let reads = shader.probes && shader.volume_light;
    chosen(reads, made.volume_light.as_deref(), "volume light")
}

/// Groups 3 and 6 for `shader`, from what the frame has made.
pub(crate) fn surface_groups(
    groups: &mut KeptBindGroups,
    shader: SurfaceShader,
    layouts: &SurfaceLayouts<'_>,
    samplers: &SurfaceSamplers<'_>,
    resources: &PassResources,
) -> Result<[BindGroup; 2], NodeError> {
    let made = Delivered::of(resources, shader)?;
    let scene = resources.scene()?;

    let contact_depth = chosen(shader.contact_shadows, made.hiz.as_deref(), "depth pyramid")?;
    let sun_maps = chosen(
        shader.sun_shadows,
        made.sun_maps.as_deref(),
        "sun shadow maps",
    )?;
    let cascades = chosen(shader.sun_shadows, made.cascades.as_deref(), "cascades")?;
    let shadows = ShadowInputs {
        contact: contact_depth.map(|depth| (&*scene.contact_shadow, depth)),
        sun: sun_maps
            .zip(cascades)
            .map(|(maps, cascades)| (maps, samplers.shadow, cascades)),
    };

    let effects = frame_effects(shader, &made, &scene, samplers)?;
    Ok([
        shadow_bind_group(groups, layouts.shadows, &shadows, "Surface Shadows"),
        fog_bind_group(groups, layouts.effects, &effects, "Surface Effects"),
    ])
}

fn frame_effects<'a>(
    shader: SurfaceShader,
    made: &'a Delivered,
    scene: &'a SceneBuffers,
    samplers: &'a SurfaceSamplers<'a>,
) -> Result<FrameEffects<'a>, NodeError> {
    let lamp_maps = chosen(
        shader.lamp_shadows,
        made.lamp_maps.as_deref(),
        "lamp shadow maps",
    )?;
    let matrices = chosen(
        shader.lamp_shadows,
        made.lamp_matrices.as_deref(),
        "lamp shadow matrices",
    )?;
    Ok(FrameEffects {
        fog: &scene.fog,
        looks: chosen(shader.looks, scene.looks.as_deref(), "looks")?,
        occlusion: chosen(shader.occlusion, made.occlusion.as_deref(), "occlusion")?,
        lamp_shadows: lamp_maps
            .zip(matrices)
            .map(|(maps, matrices)| (maps, matrices, samplers.shadow)),
        ray_shadows: chosen(
            shader.ray_shadows,
            made.ray_shadows.as_deref(),
            "ray lamp shadows",
        )?,
        probes: chosen(shader.probes, made.probes.as_ref(), "probes")?
            .map(|probes| (probes, samplers.probes)),
        probe_volumes: shader.probe_volumes && !shader.volume_light,
        volume_light: volume_light(shader, made)?,
        open_sky: chosen(
            shader.reads_open_sky(),
            made.open_sky.as_ref(),
            "openness of the sky",
        )?,
        lit_air: chosen(shader.lit_air, made.lit_air.as_ref(), "light in the air")?,
        air: chosen(
            shader.air && !shader.lit_air,
            made.air.as_ref(),
            "air volume",
        )?
        .map(|(volume, sampler)| (&**volume, &**sampler)),
        reflections: chosen(
            shader.reflection_probes,
            made.reflections.as_ref(),
            "reflection probes",
        )?,
    })
}
