//! Cube maps of the sky: as it is, as a matt surface receives it, and as rough mirrors show it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::{BindGroup, Buffer, Device, Queue, Sampler, TextureFormat, TextureView};

use crate::brdf_lut::{f32_to_f16, BrdfLut};
use crate::pbr::{create_ibl_bind_group, create_ibl_bind_group_layout};
use crate::shader_files::{self, Record};
use crate::work::{CountedDevice, CountedQueue};

mod cube_map;
mod groups;
mod picture_light;
mod picture_sun;
mod pipelines;
mod tables;

pub use self::{picture_light::PictureLight, picture_sun::PictureSun};
use cube_map::CubeMap;
use groups::Groups;
pub(crate) use pipelines::draw_into;
use pipelines::Pipelines;
use tables::AirTables;

/// Levels of the map for mirrors. The first is for smooth ones, the last for the roughest.
pub const MIRRORED_LEVELS: u32 = 5;
const MIRRORED_SIZE: u32 = 256;
const MATT_SIZE: u32 = 32;
/// Pixels along a side of a face, for a sky without a picture and at most.
const BUILT_IN_SIZE: u32 = 256;
const MAX_SIZE: u32 = 1024;
/// Texels of the table of the sky seen from the ground, as the code published with Hillaire
/// (2020) has it (ADR-0074); `TABLE_SIZE` in `sky_table.wgsl` is the same.
const TABLE_SIZE: [u32; 2] = [192, 108];
pub(crate) const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// The largest number that the format can hold.
const MAX_LIGHT: f32 = 65504.0;

/// Numbers that tell pictures and cube maps apart; 0 is none.
static NEXT_NUMBER: AtomicU64 = AtomicU64::new(1);

fn next_number() -> u64 {
    NEXT_NUMBER.fetch_add(1, Ordering::Relaxed)
}

/// A picture that shows all directions (equirectangular), in linear light.
pub struct SkyPicture {
    size: u32,
    view: TextureView,
    /// Tells it apart from other pictures, for the bindings that read it.
    number: u64,
    light: PictureLight,
}

impl SkyPicture {
    /// Sends a picture to the GPU. `pixels` are rows of red, green and blue, from the top.
    ///
    /// Returns `None` if the size is zero, too large for the GPU, or not that of `pixels`.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, width: u32, pixels: &[f32]) -> Option<Self> {
        let height = u32::try_from(pixels.len() / 3).ok()?.checked_div(width)?;
        let limit = device.limits().max_texture_dimension_2d;
        let is_whole = pixels.len() == width as usize * height as usize * 3;
        if height == 0 || width.max(height) > limit || !is_whole {
            return None;
        }
        let data: Vec<[u16; 4]> = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                [p[0], p[1], p[2], 1.0].map(|v| {
                    let light = if v.is_finite() { v } else { 0.0 };
                    f32_to_f16(light.clamp(0.0, MAX_LIGHT))
                })
            })
            .collect();
        let texture = device.make_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Sky Picture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&data),
        );
        Some(Self {
            size: (width / 4).clamp(1, MAX_SIZE).next_power_of_two(),
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            number: next_number(),
            light: picture_light::measure(width as usize, pixels),
        })
    }

    /// How bright its sun is, and the illuminance that the rest of it gives a horizontal
    /// surface, in the values of the picture.
    #[must_use]
    pub fn light(&self) -> PictureLight {
        self.light
    }
}

/// The sun that lights the sky without a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkySun {
    /// The direction towards the sun.
    pub towards: Vec3,
    /// The illuminance that the sun gives on the ground, on a surface that faces it, in lux.
    pub illuminance: f32,
}

/// What the pass of the air between the camera and the surfaces reads from the sky
/// (ADR-0072): the tables of the air and the sun that lights it.
#[derive(Clone)]
pub struct AirSource {
    /// The tables of the transmittance, of the light scattered more than once, and of the
    /// light of the sky on the ground.
    pub tables: [Arc<TextureView>; 3],
    /// Reads the tables.
    pub sampler: Arc<Sampler>,
    /// The direction towards the sun, and the light that the air is lit with: the illuminance
    /// that the sun gives on the ground times the exposure of the camera and the intensity of
    /// the sky. `None` when the sky has no air: a picture, the same light everywhere, or no
    /// sun. Surfaces are then seen as they are.
    pub sun: Option<(Vec3, f32)>,
}

/// What the sky looks like.
pub enum SkySource<'a> {
    /// The sky of a clear day, lit by `sun` (Hillaire 2020), with a factor for its light. It
    /// is dark without a sun.
    BuiltIn { intensity: f32, sun: Option<SkySun> },
    /// The same light from all directions. Its effect on every surface is known, so it is
    /// used for checking the light model.
    Uniform { brightness: f32 },
    /// A picture, turned to the left by an angle in radians.
    /// Texels brighter than `sun_limit` (in the values of the picture) are cut off to it,
    /// so that the sun of the picture is left to the scene's directional light; 0 keeps them.
    Picture {
        picture: &'a SkyPicture,
        rotation: f32,
        intensity: f32,
        sun_limit: f32,
    },
}

/// The numbers of a drawing of the sky as the shader reads them. The face and the level come
/// from the instance of the draw.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Params {
    unused: u32,
    kind: u32,
    intensity: f32,
    rotation: f32,
    /// The roughness of each level of the map for mirrors, per level.
    roughness_step: f32,
    size: f32,
    /// The luminance that texels of a picture are cut off at, or 0.
    sun_limit: f32,
    _padding: f32,
    /// Direction towards the sun, and its illuminance; 0 without a sun.
    sun: [f32; 4],
}

impl Params {
    /// The numbers with which `fs_half` and `fs_mirrored` of `cube_filter.wgsl` filter a cube
    /// map of `size` texels per side for the levels of the mirrored sky: the maps of the
    /// reflection probes (ADR-0095).
    pub(crate) fn filter(size: u32) -> Self {
        Self {
            unused: 0,
            kind: 0,
            intensity: 1.0,
            rotation: 0.0,
            roughness_step: 1.0 / (MIRRORED_LEVELS - 1) as f32,
            size: size as f32,
            sun_limit: 0.0,
            _padding: 0.0,
            sun: [0.0; 4],
        }
    }
}

/// The sky and the light that comes from it.
pub struct SkyMaps {
    pipelines: Pipelines,
    sampler: Arc<Sampler>,
    /// For turning around the edge of a picture.
    picture_sampler: Sampler,
    no_picture: TextureView,
    sky: CubeMap,
    matt: CubeMap,
    mirrored: CubeMap,
    /// The sky without a picture by latitude and longitude, for the background (ADR-0074).
    table: Arc<TextureView>,
    light: Arc<BindGroup>,
    air: AirTables,
    /// The numbers of every drawing, written before it.
    params: Buffer,
    /// The bindings of the drawings, kept while they fit.
    groups: Option<Groups>,
    /// Tells the cube maps of the sky apart, which are made again for another size.
    sky_number: u64,
    /// The shader files of the pipelines.
    shaders: Record,
}

impl SkyMaps {
    /// Creates the maps and draws a sky into them.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, source: &SkySource<'_>) -> Self {
        let sampler = |address_mode_u| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Sky Sampler"),
                address_mode_u,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let map_sampler = Arc::new(sampler(wgpu::AddressMode::ClampToEdge));
        let no_picture = device
            .make_texture(&wgpu::TextureDescriptor {
                label: Some("No Sky Picture"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let sky = new_sky(device, size_of(source));
        let matt = CubeMap::new(device, "Light on Matt Surfaces", MATT_SIZE, 1);
        let mirrored = CubeMap::new(device, "Mirrored Sky", MIRRORED_SIZE, MIRRORED_LEVELS);
        let brdf = BrdfLut::generate(device, queue);
        let light_layout = create_ibl_bind_group_layout(device);
        let light = create_ibl_bind_group(
            device,
            &light_layout,
            &brdf,
            &matt.view,
            &mirrored.view,
            &map_sampler,
        );
        let (pipelines, shaders) =
            shader_files::made(device, "sky maps", || Pipelines::new(device));
        let air = AirTables::new(device, queue, &pipelines, &matt.view);
        let table = tables::table(device, "Sky Seen from the Ground", TABLE_SIZE);
        let params = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Sky Maps"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut maps = Self {
            params,
            groups: None,
            sky_number: next_number(),
            shaders,
            air,
            pipelines,
            picture_sampler: sampler(wgpu::AddressMode::Repeat),
            sampler: map_sampler,
            no_picture,
            sky,
            matt,
            mirrored,
            table: Arc::new(table.create_view(&wgpu::TextureViewDescriptor::default())),
            light: Arc::new(light),
        };
        maps.draw(device, queue, source);
        maps
    }

    /// Replaces the sky.
    pub fn update(&mut self, device: &Device, queue: &Queue, source: &SkySource<'_>) {
        let size = size_of(source);
        if self.sky.texture.width() != size {
            self.sky = new_sky(device, size);
            self.sky_number = next_number();
        }
        self.draw(device, queue, source);
    }

    /// Makes the pipelines and the tables of the air again when a shader file that they read
    /// changed, in a program that reads its shaders from the sources (REQ-RND-074). Returns
    /// whether they were made again: the maps are then to be drawn again ([`Self::update`]).
    pub fn follow_shaders(&mut self, device: &Device, queue: &Queue) -> bool {
        let make = || Pipelines::new(device);
        let Some(pipelines) = shader_files::remade(device, "sky maps", &mut self.shaders, make)
        else {
            return false;
        };
        self.air = AirTables::new(device, queue, &pipelines, &self.matt.view);
        self.pipelines = pipelines;
        self.groups = None;
        true
    }

    /// The sky itself.
    #[must_use]
    pub fn sky(&self) -> &Arc<TextureView> {
        &self.sky.view
    }

    /// The table of the sky seen from the ground (ADR-0074): what the background shows when
    /// the sky is the sky without a picture and has a sun. It holds nothing otherwise.
    #[must_use]
    pub fn sky_table(&self) -> &Arc<TextureView> {
        &self.table
    }

    /// The light of the sky on matt surfaces: for each direction, the irradiance of a surface
    /// that faces it, divided by pi.
    #[must_use]
    pub fn matt(&self) -> &Arc<TextureView> {
        &self.matt.view
    }

    /// The sky in mirrors of rising roughness, one for each level.
    #[must_use]
    pub fn mirrored(&self) -> &Arc<TextureView> {
        &self.mirrored.view
    }

    /// Sampler for all maps.
    #[must_use]
    pub fn sampler(&self) -> &Arc<Sampler> {
        &self.sampler
    }

    /// The tables of the air, for the pass of the air between the camera and the surfaces,
    /// with the sun that lights it: `None` when the sky has no air.
    #[must_use]
    pub fn air(&self, sun: Option<(Vec3, f32)>) -> AirSource {
        let (tables, sampler) = self.air.shared();
        AirSource {
            tables,
            sampler,
            sun,
        }
    }

    /// Bindings of the light for shaders of surfaces (group 5).
    #[must_use]
    pub fn light(&self) -> &Arc<BindGroup> {
        &self.light
    }

    fn draw(&mut self, device: &Device, queue: &Queue, source: &SkySource<'_>) {
        let (params, picture) = self.params_of(source);
        queue.upload_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let fits = |groups: &Groups| groups.fit(picture.0, self.sky_number);
        if !self.groups.as_ref().is_some_and(fits) {
            let view = picture.1.unwrap_or(&self.no_picture);
            let groups = Groups::new(device, self, (picture.0, view), &self.params);
            self.groups = Some(groups);
        }
        let groups = self.groups.as_ref().expect("the bindings were just made");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Sky Maps"),
        });
        let pipelines = &self.pipelines;
        let mut draw = |pipeline, target, group, first| {
            pipelines.draw_cube(&mut encoder, pipeline, target, (group, first));
        };
        draw(&pipelines.sky, (&self.sky, 0), &groups.sky, 0);
        for (level, group) in (1..).zip(&groups.halves) {
            draw(&pipelines.half, (&self.sky, level), group, 0);
        }
        draw(&pipelines.matt, (&self.matt, 0), &groups.filters, 0);
        for level in 0..MIRRORED_LEVELS {
            let target = (&self.mirrored, level);
            draw(&pipelines.mirrored, target, &groups.filters, 6 * level);
        }
        if params.kind == 0 && params.sun[3] > 0.0 {
            pipelines.draw(
                &mut encoder,
                &pipelines.table,
                &self.table,
                &groups.sky,
                0..1,
            );
        }
        queue.submit(Some(encoder.finish()));
    }

    /// The numbers of the drawings for a sky, and the picture that they read with its number,
    /// or 0 and none.
    fn params_of<'a>(&self, source: &SkySource<'a>) -> (Params, (u64, Option<&'a TextureView>)) {
        let mut params = Params {
            unused: 0,
            kind: 0,
            intensity: 1.0,
            rotation: 0.0,
            roughness_step: 1.0 / (MIRRORED_LEVELS - 1) as f32,
            size: self.sky.texture.width() as f32,
            sun_limit: 0.0,
            _padding: 0.0,
            sun: [0.0; 4],
        };
        let mut picture = (0, None);
        match source {
            SkySource::BuiltIn { intensity, sun } => {
                params.intensity = *intensity;
                if let Some(sun) = sun.filter(|sun| sun.towards.length_squared() > 0.0) {
                    let towards = sun.towards.normalize();
                    params.sun = towards.extend(sun.illuminance.max(0.0)).to_array();
                }
            }
            SkySource::Uniform { brightness } => (params.kind, params.intensity) = (1, *brightness),
            SkySource::Picture {
                picture: shown,
                rotation,
                intensity,
                sun_limit,
            } => {
                picture = (shown.number, Some(&shown.view));
                params.sun_limit = sun_limit.max(0.0);
                (params.kind, params.intensity, params.rotation) = (2, *intensity, *rotation);
            }
        }
        (params, picture)
    }
}

/// Pixels along a side of the faces that a sky needs.
fn size_of(source: &SkySource<'_>) -> u32 {
    match source {
        SkySource::Picture { picture, .. } => picture.size,
        SkySource::BuiltIn { .. } => BUILT_IN_SIZE,
        // One pixel shows the same light everywhere.
        SkySource::Uniform { .. } => 1,
    }
}

fn new_sky(device: &Device, size: u32) -> CubeMap {
    CubeMap::new(device, "Sky", size, size.ilog2() + 1)
}

#[cfg(test)]
mod tests {
    use super::TABLE_SIZE;

    const TABLE_SHADER: &str = include_str!("../shaders/sky_table.wgsl");
    const AIR_SHADER: &str = include_str!("../shaders/atmosphere.wgsl");

    /// The number that the shader `source` gives the constant `name`.
    fn constant(source: &str, name: &str) -> f64 {
        let start = format!("const {name}: f32 = ");
        let line = source
            .lines()
            .find_map(|line| line.strip_prefix(start.as_str()));
        let value = line.expect("the shader has the constant");
        value.trim_end_matches(';').parse().expect("a number")
    }

    #[test]
    fn the_table_of_the_sky_has_the_size_that_its_shader_reads() {
        let [width, height] = TABLE_SIZE;
        let size = format!("const TABLE_SIZE: vec2<f32> = vec2<f32>({width}.0, {height}.0);");
        assert!(
            TABLE_SHADER.contains(&size),
            "`sky_table.wgsl` has another size"
        );
    }

    #[test]
    fn the_horizon_of_the_table_is_that_of_the_viewer_of_the_sky() {
        let ground = constant(AIR_SHADER, "BOTTOM");
        let height = constant(AIR_SHADER, "VIEWER_HEIGHT");
        let dip = ((2.0 * ground * height + height * height).sqrt() / (ground + height)).asin();
        let table = constant(TABLE_SHADER, "HORIZON_DIP");
        assert!(
            (table / dip - 1.0).abs() < 1e-4,
            "{table} in place of {dip}"
        );
    }
}
