//! What passes make for the passes after them in the same frame.

use std::collections::HashMap;
use std::sync::Arc;

use wgpu::{Buffer, Sampler, TextureView};

use crate::gi::{ProbeReach, ProbeResources};
use crate::graph::TextureHandle;
use crate::reflection_probes::Reflections;

/// What the passes of one frame make for the passes after them.
///
/// The pass that makes a field fills it when it runs. A field is `None` until then, and in a
/// frame without the pass that makes it. The fields are empty again at the start of each frame.
#[derive(Default)]
pub struct PassOutputs {
    /// Not 0 at each pixel that level water drew: it mirrors by itself. None in a frame without.
    pub(crate) water_marks: Option<Arc<TextureView>>,
    /// The shadow maps of the sun, one layer for each cascade. Made by the shadows of the sun.
    pub shadow_maps: Option<Arc<TextureView>>,
    /// `CsmUniform`: how the cascades of the sun are read. Made by the shadows of the sun.
    pub cascades: Option<Arc<Buffer>>,
    /// The shadow maps of point and spot lights. Made by the shadows of lamps.
    pub lamp_shadow_maps: Option<Arc<TextureView>>,
    /// How [`Self::lamp_shadow_maps`] are read. Made by the shadows of lamps.
    pub lamp_shadows: Option<Arc<Buffer>>,
    /// Visibility of one sized lamp at each deferred receiver, including fallback weight.
    pub ray_shadows: Option<Arc<Buffer>>,
    /// The probes with the indirect light. Made by the pass of indirect light.
    pub probes: Option<ProbeResources>,
    /// Where the air may read [`Self::probes`]. Made by the same pass.
    pub probe_reach: Option<ProbeReach>,
    /// The light of the probes at each pixel, for the deferred lighting of a scene with
    /// volumes of probes (ADR-0119). Made by the pass `volume_light`.
    pub volume_light: Option<Arc<Buffer>>,
    /// What the reflection probes show, once one can be read. Made by the pass of the
    /// reflection probes.
    pub reflections: Option<Reflections>,
    /// The part of the sky that each place sees. Made by the pass of the openness of the sky.
    pub open_sky: Option<super::OpenSkyOutput>,
    /// The volume of the air between the camera and the surfaces, and the sampler that reads
    /// it. Made by the pass of the air.
    pub air: Option<(Arc<TextureView>, Arc<Sampler>)>,
    /// The light in the air, in one texture with a copy of [`Self::air`] (ADR-0174). Made by
    /// its pass.
    pub lit_air: Option<super::LitAirOutput>,
    /// Base colour and metallic, for deferred lighting. Made by the G-buffer.
    pub base_color: Option<Arc<TextureView>>,
    /// Light that surfaces send out, for deferred lighting. Made by the G-buffer.
    pub emissive: Option<Arc<TextureView>>,
    /// The picture through the lens of the camera, which the passes after it work on. Made by
    /// the lens.
    pub lens: Option<Arc<TextureView>>,
    /// Bloom, for the tone mapping. Made by its pass.
    pub bloom: Option<Arc<TextureView>>,
    /// The factor for the light, chosen from the brightness of the picture. Made by the
    /// automatic exposure.
    pub exposure: Option<Arc<Buffer>>,
    /// The bilateral grid of the brightness of the picture and a wide blur of it, for the
    /// tone mapping. Made by local exposure.
    pub local_exposure: Option<(Arc<TextureView>, Arc<TextureView>)>,
    /// The textures that passes made and gave by their handles, with `PassResources::give`.
    pub(crate) given: HashMap<TextureHandle, Arc<TextureView>>,
}
