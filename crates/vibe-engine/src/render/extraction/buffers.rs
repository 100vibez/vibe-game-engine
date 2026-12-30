//! The buffers of the view and the scene, made in the first frame and written with what was
//! read from the world in the next ones (#382).

use glam::Vec3;
use std::sync::Arc;

use vibe_renderer::fog::{FogMode, FogSettings, FogUniform};
use vibe_renderer::pass::{SceneBuffers, ViewBuffers};
use vibe_renderer::work::{CountedDevice, CountedQueue};
use vibe_renderer::{
    CameraUniformPbr, ContactShadowUniform, ContactShadows, LampUniform, LightClusters, Lighting,
    LightingUniform, LookRows, RenderConfig, SkyboxUniform,
};
use wgpu::{Buffer, BufferUsages, Device, Queue};

use super::{CameraData, TEXTURE_LOD_BIAS};
use air::{air_of, EVERY_ROW};

mod air;

/// The label of the buffer of the looks of surfaces.
const LOOKS: &str = "Surface Looks";

/// What the buffers of the view and the scene are made from in a frame.
pub(crate) struct FrameData<'a> {
    /// The camera, with the jitter of the frame if frames are mixed.
    pub camera: &'a CameraData,
    /// The camera without jitter, which the sky is drawn with.
    pub sky_camera: &'a CameraData,
    /// Whether frames are mixed, which makes the textures of materials sharper.
    pub mixes_frames: bool,
    /// Whether the sky is drawn from its picture, not in one colour.
    pub sky_visible: bool,
    /// The disc of the sun in the sky: the direction towards it, and the illuminance that it
    /// gives, with the exposure of the camera.
    pub sun_disc: Option<(Vec3, f32)>,
    /// The light of the scene, with the lamps that cast shadows given their layers.
    pub lighting: &'a Lighting,
    /// The fog of the scene.
    pub fog: &'a FogSettings,
    /// The configuration that the passes draw with.
    pub config: &'a RenderConfig,
    /// The table of the looks of surfaces, in a scene with looks.
    pub looks: Option<LookRows>,
    /// The rows of the looks that have no bands, as bits (`LookNames::without_bands`).
    pub looks_without_bands: u32,
}

/// The buffers of the view and the scene, kept from frame to frame.
///
/// The passes find the same buffers in every frame. A buffer is made again only when its
/// contents grow beyond it, which only the lamps and the lists of lamps can. Each buffer is
/// written at most once per frame, and only when its contents changed. A write takes effect
/// at the next submission, so every pass of the frame sees the contents of this frame; a
/// second view in the same submission would need buffers of its own.
pub(crate) struct FrameBuffers {
    camera: KeptBuffer,
    sky: KeptBuffer,
    lighting: KeptBuffer,
    lamp_lists: KeptBuffer,
    lamps: KeptBuffer,
    fog: KeptBuffer,
    contact_shadow: KeptBuffer,
    /// The table of the looks, in a frame in which one of them says something. The surface
    /// shader reads looks only when it is there.
    looks: Option<KeptBuffer>,
    /// Whether the fog of the frame is on.
    fog_enabled: bool,
    /// Whether it scatters the light of lamps and of the sun.
    fog_scatters: bool,
    /// The contents of `lamps`, for the choice of the parts of the air close to lamps.
    lamp_values: Arc<[LampUniform]>,
    /// See [`air_of`].
    air_version: u64,
}

impl FrameBuffers {
    /// Makes the buffers with the contents of the first frame.
    pub(crate) fn new(gpu: (&Device, &Queue), data: &FrameData<'_>) -> Self {
        let contents = Contents::new(data);
        let (uniform, storage) = (BufferUsages::UNIFORM, BufferUsages::STORAGE);
        let make = |label, usage, bytes| KeptBuffer::new(gpu, label, usage, bytes, 0);
        let looks = contents.looks.as_ref();
        Self {
            looks: looks.map(|rows| make(LOOKS, uniform, bytemuck::bytes_of(rows))),
            camera: make("Camera Uniform Buffer", uniform, contents.camera()),
            sky: make("Skybox Uniform Buffer", uniform, contents.sky()),
            lighting: make("Lighting", uniform, contents.lighting()),
            lamp_lists: KeptBuffer::new(
                gpu,
                "Lamp Lists",
                storage,
                contents.lists(),
                LAMP_LISTS_ROOM,
            ),
            lamps: make("Lamps", storage, contents.lamps()),
            fog: make("Fog Uniform Buffer", uniform, contents.fog()),
            contact_shadow: make(
                "Contact Shadow Uniform Buffer",
                uniform,
                contents.contact_shadow(),
            ),
            fog_enabled: data.fog.enabled,
            fog_scatters: scatters(data.fog),
            lamp_values: data.lighting.lamps.as_slice().into(),
            air_version: contents.air_version,
        }
    }

    /// Writes the contents of a frame into the buffers.
    pub(crate) fn write(&mut self, gpu: (&Device, &Queue), data: &FrameData<'_>) {
        let contents = Contents::new(data);
        self.camera.write(gpu, contents.camera());
        self.sky.write(gpu, contents.sky());
        self.lighting.write(gpu, contents.lighting());
        self.lamp_lists.write(gpu, contents.lists());
        self.lamps.write(gpu, contents.lamps());
        self.fog.write(gpu, contents.fog());
        self.contact_shadow.write(gpu, contents.contact_shadow());
        self.write_looks(gpu, contents.looks.as_ref());
        self.fog_enabled = data.fog.enabled;
        self.fog_scatters = scatters(data.fog);
        self.air_version = contents.air_version;
        let lamps = data.lighting.lamps.as_slice();
        if bytemuck::cast_slice::<_, u8>(&self.lamp_values) != bytemuck::cast_slice::<_, u8>(lamps)
        {
            self.lamp_values = lamps.into();
        }
    }

    /// Writes the table of the looks, and makes its buffer for the first scene with looks.
    fn write_looks(&mut self, gpu: (&Device, &Queue), rows: Option<&LookRows>) {
        let Some(rows) = rows else {
            self.looks = None;
            return;
        };
        let bytes = bytemuck::bytes_of(rows);
        match &mut self.looks {
            Some(looks) => looks.write(gpu, bytes),
            None => {
                let usage = BufferUsages::UNIFORM;
                self.looks = Some(KeptBuffer::new(gpu, LOOKS, usage, bytes, 0));
            }
        }
    }

    /// The buffers made from the camera of the view.
    pub(crate) fn view(&self) -> ViewBuffers {
        ViewBuffers {
            camera: Arc::clone(&self.camera.buffer),
            sky: Arc::clone(&self.sky.buffer),
            lighting: Arc::clone(&self.lighting.buffer),
            lamp_lists: Arc::clone(&self.lamp_lists.buffer),
        }
    }

    /// The buffers that are the same for every view.
    pub(crate) fn scene(&self) -> SceneBuffers {
        SceneBuffers {
            lamps: Arc::clone(&self.lamps.buffer),
            fog: Arc::clone(&self.fog.buffer),
            fog_enabled: self.fog_enabled,
            fog_scatters: self.fog_scatters,
            lamp_values: Arc::clone(&self.lamp_values),
            contact_shadow: Arc::clone(&self.contact_shadow.buffer),
            looks: self.looks.as_ref().map(|looks| Arc::clone(&looks.buffer)),
            air_version: self.air_version,
        }
    }
}

/// Whether the fog scatters light on its way (ADR-0174): only light that falls off evenly with
/// the way through the fog can be added up along a ray.
fn scatters(fog: &FogSettings) -> bool {
    fog.enabled && fog.lit && fog.mode == FogMode::Exponential && fog.density > 0.0
}

/// Bytes that the lists of lamps have room for at first: 64 lamps in each of their 3,456 blocks.
/// How long the lists are depends on the place of the camera, so a size that follows the first
/// frame would be outgrown when the camera moves.
const LAMP_LISTS_ROOM: u64 = 1 << 20;

/// A buffer can not be empty, so a scene without lamps has one lamp of zeros.
const NO_LAMP: [u8; size_of::<LampUniform>()] = [0; size_of::<LampUniform>()];

/// The contents of the buffers in a frame.
struct Contents<'a> {
    camera: CameraUniformPbr,
    sky: SkyboxUniform,
    lighting: LightingUniform,
    /// See `LightClusters::lists`.
    lists: Vec<u32>,
    lamps: &'a [LampUniform],
    fog: FogUniform,
    contact_shadow: ContactShadowUniform,
    /// See [`air_of`].
    air_version: u64,
    /// See [`FrameBuffers::looks`].
    looks: Option<LookRows>,
}

/// The sky as the camera sees it, with the disc of the sun if it has one.
fn sky_uniform(data: &FrameData<'_>) -> SkyboxUniform {
    let sky = data.sky_camera;
    let uniform = SkyboxUniform::new(sky.view, sky.projection, sky.position, data.sky_visible);
    match data.sun_disc {
        Some((towards, illuminance)) => uniform.with_sun(towards, illuminance),
        None => uniform,
    }
}

/// The fog, lit by the first directional light and the ambient light of the scene, after the
/// exposure (ADR-0129).
fn fog_uniform(fog: &FogSettings, lighting: &Lighting) -> FogUniform {
    let uniform = &lighting.uniform;
    let rgb = |part: &[f32; 4]| Vec3::from_slice(&part[..3]);
    let sun = (uniform.num_directional > 0).then(|| {
        let light = &uniform.directional_lights[0];
        (-rgb(&light.direction), rgb(&light.color))
    });
    FogUniform::from(fog).lit_by(sun, rgb(&uniform.ambient_color))
}

impl<'a> Contents<'a> {
    fn new(data: &FrameData<'a>) -> Self {
        let camera = data.camera;
        let mut camera_uniform =
            CameraUniformPbr::from_matrices(camera.view, camera.projection, camera.position);
        camera_uniform.exposure[0] = data.lighting.uniform.exposure;
        // The material shaders read the bias from the unused fourth part of the position.
        camera_uniform.camera_position[3] = if data.mixes_frames {
            TEXTURE_LOD_BIAS
        } else {
            0.0
        };

        // The lights, sorted for the camera.
        let lamps = data.lighting.lamps.as_slice();
        let clusters = LightClusters::new(lamps, &camera.view, &camera.projection, camera.near);
        let mut lighting = data.lighting.uniform;
        lighting.clusters = clusters.uniform;

        let contact_shadow = contact_shadow(data.config);
        let fog = fog_uniform(data.fog, data.lighting);
        let (air_version, left_out) = air_of(&fog, data.looks.as_ref(), data.looks_without_bands);
        // Without looks no row is written beside an occlusion: no shader takes it out again.
        camera_uniform.exposure[2] = left_out.unwrap_or(EVERY_ROW) as f32;

        Self {
            camera: camera_uniform,
            sky: sky_uniform(data),
            lighting,
            lists: clusters.lists,
            lamps,
            fog,
            contact_shadow,
            air_version,
            looks: data.looks.filter(|_| left_out.is_some()),
        }
    }

    fn camera(&self) -> &[u8] {
        bytemuck::bytes_of(&self.camera)
    }

    fn sky(&self) -> &[u8] {
        bytemuck::bytes_of(&self.sky)
    }

    fn lighting(&self) -> &[u8] {
        bytemuck::bytes_of(&self.lighting)
    }

    fn lists(&self) -> &[u8] {
        bytemuck::cast_slice(&self.lists)
    }

    fn lamps(&self) -> &[u8] {
        match self.lamps {
            [] => &NO_LAMP,
            lamps => bytemuck::cast_slice(lamps),
        }
    }

    fn fog(&self) -> &[u8] {
        bytemuck::bytes_of(&self.fog)
    }

    fn contact_shadow(&self) -> &[u8] {
        bytemuck::bytes_of(&self.contact_shadow)
    }
}

/// A buffer kept from frame to frame, which is written only when its contents change.
///
/// A storage buffer has room to grow, so that a list that grows a little when the camera
/// moves does not need a new buffer. A uniform buffer has the size of its contents.
struct KeptBuffer {
    buffer: Arc<Buffer>,
    label: &'static str,
    usage: BufferUsages,
    /// What was written last.
    written: Vec<u8>,
}

impl KeptBuffer {
    /// Makes a buffer with `data`, and with room for at least `room` bytes.
    fn new(
        (device, queue): (&Device, &Queue),
        label: &'static str,
        usage: BufferUsages,
        data: &[u8],
        room: u64,
    ) -> Self {
        let usage = usage | BufferUsages::COPY_DST;
        let buffer = make_buffer(device, label, usage, data.len(), room);
        queue.upload_buffer(&buffer, 0, data);
        Self {
            buffer,
            label,
            usage,
            written: data.to_vec(),
        }
    }

    /// Sends `data` to the buffer, unless the buffer holds it already. Contents that do not
    /// fit get a new, larger buffer. Shorter contents leave the rest of the buffer as it was:
    /// the shaders read the lamps and the lists only as far as the lighting and the heads of
    /// the lists say.
    fn write(&mut self, (device, queue): (&Device, &Queue), data: &[u8]) {
        if self.written == data {
            return;
        }
        if data.len() as u64 > self.buffer.size() {
            self.buffer = make_buffer(device, self.label, self.usage, data.len(), 0);
        }
        queue.upload_buffer(&self.buffer, 0, data);
        self.written.clear();
        self.written.extend_from_slice(data);
    }
}

/// Makes a buffer for contents of `len` bytes, with room to grow if it is a storage buffer, and
/// with at least `room` bytes.
fn make_buffer(
    device: &Device,
    label: &str,
    usage: BufferUsages,
    len: usize,
    room: u64,
) -> Arc<Buffer> {
    let len = len as u64;
    let size = if usage.contains(BufferUsages::STORAGE) {
        // At least a quarter more, as a power of two.
        (len + len / 4).next_power_of_two()
    } else {
        len
    };
    Arc::new(device.make_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(room),
        usage,
        mapped_at_creation: false,
    }))
}

/// The settings of contact shadows. Only a shader that contains them reads them.
fn contact_shadow(config: &RenderConfig) -> ContactShadowUniform {
    match config.contact_shadows {
        ContactShadows::ScreenSpace(settings) => ContactShadowUniform::from(&settings),
        ContactShadows::None => ContactShadowUniform::default(),
    }
}
