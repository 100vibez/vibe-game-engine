//! The textures of materials on the GPU.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use glam::Vec3;
use vibe_assets::gpu_texture::{GpuTexture, TextureContent, TextureImporter};
use vibe_assets::{PictureSettings, TextureEdges, TextureFilter};
use vibe_renderer::work::{CountedDevice, WorkCounter};
use vibe_renderer::{create_material_sampler, SampledView};

use super::copies::{Made, Makers};
use super::texture_upload::{LevelData, Uploads};
use super::TextureSettings;

mod glass;
mod pictures;
mod spread;

pub(super) use pictures::{of_files, Picture, PictureSource, TextureId};

/// The textures of a material: base colour, metallic and roughness, normal, emissive and
/// occlusion.
pub(super) type MaterialTextures = [Option<TextureId>; 5];

/// What each texture of a material holds, in the order of [`MaterialTextures`].
pub(super) const MATERIAL_CONTENTS: [TextureContent; 5] = [
    TextureContent::Color,
    TextureContent::MetallicRoughness,
    TextureContent::Normal,
    TextureContent::Color,
    TextureContent::Occlusion,
];

/// A texture is known by its picture, and by what it is used for. One image can hold
/// roughness and occlusion, for example, and becomes a texture for each.
type Key = (TextureId, TextureContent);

/// What decides the sampler of a texture.
type Sampling = (TextureFilter, TextureEdges);

/// A texture on the GPU.
struct OnGpu {
    texture: wgpu::Texture,
    view: Arc<wgpu::TextureView>,
    /// Memory of the GPU that the texture needs.
    bytes: usize,
}

/// A loaded base-colour view and the sampling settings used by the raster material.
#[derive(PartialEq, Eq)]
pub(super) struct RasterColorCoverage {
    pub view: Arc<wgpu::TextureView>,
    pub size: [u32; 2],
    pub filter: wgpu::FilterMode,
    pub edges: wgpu::AddressMode,
}

/// All textures of materials that are loaded.
pub(super) struct Textures {
    device: wgpu::Device,
    queue: wgpu::Queue,
    uploads: Uploads,
    importer: Arc<TextureImporter>,
    loaded: HashMap<Key, OnGpu>,
    /// Pictures that could not be made into textures. They are reported once, and not tried
    /// again.
    failed: HashSet<Key>,
    /// Textures that a thread is making.
    making: HashSet<Key>,
    /// Average colour of each colour texture.
    average_colors: HashMap<TextureId, Vec3>,
    /// How the textures of each picture are read (REQ-RND-041).
    samplings: HashMap<TextureId, Sampling>,
    /// The samplers in use, one for each kind.
    samplers: HashMap<Sampling, wgpu::Sampler>,
    /// Memory that the textures need.
    bytes: usize,
    /// Time that loading has taken.
    time: Duration,
    /// Memory of the GPU that textures may use, in bytes, in place of what the GPU has: a
    /// texture that needs more is refused with the error that `wgpu` gives for a full memory.
    /// The memory of a real GPU also depends on the other programs, so a test cannot be sure
    /// of what it refuses.
    #[cfg(test)]
    memory: Option<usize>,
}

impl Textures {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, settings: &TextureSettings) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            uploads: Uploads::default(),
            importer: Arc::new(settings.importer(device, queue)),
            loaded: HashMap::new(),
            failed: HashSet::new(),
            making: HashSet::new(),
            average_colors: HashMap::new(),
            samplings: HashMap::new(),
            samplers: HashMap::new(),
            bytes: 0,
            time: Duration::ZERO,
            #[cfg(test)]
            memory: None,
        }
    }

    /// What prepares the images. Other threads can use it while textures are added.
    pub fn importer(&self) -> Arc<TextureImporter> {
        Arc::clone(&self.importer)
    }

    /// Returns a loaded texture.
    pub fn view(&self, id: TextureId, content: TextureContent) -> Option<&wgpu::TextureView> {
        Some(&self.loaded.get(&(id, content))?.view)
    }

    /// Returns a loaded texture with the sampler that the settings of its picture ask for.
    pub fn sampled(&self, id: TextureId, content: TextureContent) -> Option<SampledView<'_>> {
        let view = self.view(id, content)?;
        let sampler = self.samplers.get(self.samplings.get(&id)?)?;
        Some(SampledView { view, sampler })
    }

    /// The width and the height of a loaded texture.
    pub fn size(&self, id: TextureId, content: TextureContent) -> Option<[u32; 2]> {
        let texture = &self.loaded.get(&(id, content))?.texture;
        Some([texture.width(), texture.height()])
    }

    /// The actual loaded colour view and sampling parameters for the ray coverage packer.
    pub fn raster_coverage(&self, id: TextureId) -> Option<RasterColorCoverage> {
        let texture = self.loaded.get(&(id, TextureContent::Color))?;
        let (filter, edges) = sampling_modes(*self.samplings.get(&id)?);
        Some(RasterColorCoverage {
            view: texture.view.clone(),
            size: [texture.texture.width(), texture.texture.height()],
            filter,
            edges,
        })
    }

    /// Whether the settings of a picture ask to read it pixel by pixel.
    pub fn is_nearest(&self, id: TextureId) -> bool {
        let sampling = self.samplings.get(&id);
        sampling.is_some_and(|(filter, _)| *filter == TextureFilter::Nearest)
    }

    /// Notes how the textures of a picture are read.
    fn set_sampling(&mut self, id: TextureId, settings: PictureSettings) {
        let sampling = (settings.filter, settings.edges);
        self.samplings.insert(id, sampling);
        let sampler = || sampler(&self.device, sampling);
        self.samplers.entry(sampling).or_insert_with(sampler);
    }

    /// The average of a colour texture, in linear light.
    pub fn average_color(&self, id: TextureId) -> Option<Vec3> {
        self.average_colors.get(&id).copied()
    }

    /// Memory of the GPU that all textures need, in bytes.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Time that loading textures has taken so far.
    pub fn time(&self) -> Duration {
        self.time
    }

    /// Counts time that was spent on loading textures.
    pub fn add_time(&mut self, time: Duration) {
        self.time += time;
    }

    /// Whether a texture is made, or could not be made.
    pub fn knows(&self, id: TextureId, content: TextureContent) -> bool {
        let key = (id, content);
        self.loaded.contains_key(&key) || self.failed.contains(&key)
    }

    /// Whether a thread is making a texture.
    pub fn is_making(&self, id: TextureId, content: TextureContent) -> bool {
        self.making.contains(&(id, content))
    }

    /// Whether a thread is making any texture.
    pub fn is_making_any(&self) -> bool {
        !self.making.is_empty()
    }

    /// The textures that threads are making.
    pub fn making(&self) -> impl Iterator<Item = Key> + '_ {
        self.making.iter().copied()
    }

    /// Asks the threads to make the textures of a picture, one for each content. Nothing is
    /// asked twice: a content that is made, failed or being made is left out. `name` is for
    /// messages.
    pub fn request(
        &mut self,
        makers: &mut Makers,
        (id, name): (TextureId, &str),
        contents: &[TextureContent],
        source: PictureSource,
    ) {
        let is_new = |content: &&TextureContent| {
            !self.knows(id, **content) && !self.making.contains(&(id, **content))
        };
        let contents: Vec<TextureContent> = contents.iter().filter(is_new).copied().collect();
        if contents.is_empty() {
            return;
        }
        self.making
            .extend(contents.iter().map(|content| (id, *content)));
        let settings = source.settings();
        self.set_sampling(id, settings);
        let (importer, counter) = (self.importer(), WorkCounter::current());
        let made = move |textures, name: &str, contents: &[TextureContent]| Made::Textures {
            id,
            name: name.to_owned(),
            contents: contents.to_vec(),
            textures,
        };
        let lost = made(
            Err("the image could not be prepared".to_string()),
            name,
            &contents,
        );
        let name = name.to_owned();
        let work = move || {
            let _work = counter.as_ref().map(WorkCounter::enter);
            let textures = importer.import_with(&name, source.bytes(), &contents, settings);
            made(textures.map_err(|err| err.to_string()), &name, &contents)
        };
        makers.make(work, lost);
    }

    /// Takes the textures that a thread has made, and sends them to the GPU. A picture that
    /// could not be made into textures is left out, and the reason is given back for the
    /// caller to report.
    pub fn take(
        &mut self,
        (id, name): (TextureId, &str),
        contents: &[TextureContent],
        textures: Result<Vec<GpuTexture>, String>,
    ) -> Result<(), String> {
        for content in contents {
            self.making.remove(&(id, *content));
        }
        let taken = textures.map(|textures| {
            for texture in &textures {
                self.add(id, name, texture);
            }
        });
        // What is not there now is not asked for again.
        let missing = contents.iter().filter(|content| !self.knows(id, **content));
        let missing: Vec<Key> = missing.map(|content| (id, *content)).collect();
        self.failed.extend(missing);
        taken
    }

    /// Sends a texture to the GPU. If it does not fit, it is reported and left out. `name`
    /// is what messages and the tools of the GPU call it.
    pub fn add(&mut self, id: TextureId, name: &str, texture: &GpuTexture) {
        let key = (id, texture.content);
        let on_gpu = match self.upload(name, texture) {
            Ok(on_gpu) => on_gpu,
            Err(error) => {
                log::error!("{}", does_not_fit(name, texture, &error));
                self.failed.insert(key);
                return;
            }
        };
        if texture.content == TextureContent::Color {
            let average = Vec3::from(texture.average_color);
            self.average_colors.insert(id, average);
        }
        let bytes = texture.bytes();
        self.bytes += bytes;
        let on_gpu = OnGpu {
            view: Arc::new(on_gpu.create_view(&wgpu::TextureViewDescriptor::default())),
            texture: on_gpu,
            bytes,
        };
        if let Some(before) = self.loaded.insert(key, on_gpu) {
            self.bytes -= before.bytes;
        }
    }

    /// Makes a texture and fills it, or returns the error if the memory is not enough.
    fn upload(&mut self, name: &str, texture: &GpuTexture) -> Result<wgpu::Texture, wgpu::Error> {
        #[cfg(test)]
        if let Some(error) = self.refusal(texture) {
            return Err(error);
        }
        let on_gpu = make(&self.device, name, texture)?;
        let levels: Vec<_> = (0..texture.levels.len())
            .map(|level| LevelData {
                bytes: &texture.levels[level],
                bytes_per_row: texture.bytes_per_row(level),
            })
            .collect();
        self.uploads
            .fill(&self.device, &self.queue, &on_gpu, &levels)?;
        Ok(on_gpu)
    }

    /// Frees the textures of every picture for which `is_kept` says no, and forgets what is
    /// known about it. A texture leaves the GPU when nothing draws with it any more.
    pub fn keep_only(&mut self, is_kept: impl Fn(TextureId) -> bool) {
        let mut freed = 0;
        self.loaded.retain(|(id, _), texture| {
            let kept = is_kept(*id);
            if !kept {
                freed += texture.bytes;
            }
            kept
        });
        self.bytes -= freed;
        self.failed.retain(|(id, _)| is_kept(*id));
        self.average_colors.retain(|id, _| is_kept(*id));
        // A picture that is loaded again before its textures are made is not asked for again.
        let making: HashSet<TextureId> = self.making.iter().map(|(id, _)| *id).collect();
        self.samplings
            .retain(|id, _| is_kept(*id) || making.contains(id));
    }

    /// Forgets textures that a thread made and that are not taken.
    pub fn leave(&mut self, id: TextureId, contents: &[TextureContent]) {
        for content in contents {
            self.making.remove(&(id, *content));
        }
    }

    /// Lets the textures from now on use only as much memory of the GPU as they use now.
    #[cfg(test)]
    pub fn fill_memory(&mut self) {
        self.memory = Some(self.bytes);
    }

    /// The error of `wgpu` for a full memory, if a texture does not fit into the memory that
    /// [`Self::fill_memory`] left.
    #[cfg(test)]
    fn refusal(&self, texture: &GpuTexture) -> Option<wgpu::Error> {
        let memory = self.memory?;
        (self.bytes + texture.bytes() > memory).then(|| wgpu::Error::OutOfMemory {
            source: "the memory for textures is full".into(),
        })
    }

    /// The number of textures on the GPU.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.loaded.len()
    }
}

/// The message for a texture for which the memory was not enough.
fn does_not_fit(name: &str, texture: &GpuTexture, error: &wgpu::Error) -> String {
    format!(
        "Texture '{name}' ({}x{}, {:.1} MB) does not fit into the memory of the GPU, and is \
         left out: {error}",
        texture.width,
        texture.height,
        texture.bytes() as f64 / 1e6
    )
}

fn sampler(device: &wgpu::Device, sampling: Sampling) -> wgpu::Sampler {
    let (filter, edges) = sampling_modes(sampling);
    create_material_sampler(device, filter, edges)
}

fn sampling_modes((filter, edges): Sampling) -> (wgpu::FilterMode, wgpu::AddressMode) {
    let filter = match filter {
        TextureFilter::Linear => wgpu::FilterMode::Linear,
        TextureFilter::Nearest => wgpu::FilterMode::Nearest,
    };
    let edges = match edges {
        TextureEdges::Repeat => wgpu::AddressMode::Repeat,
        TextureEdges::Clamp => wgpu::AddressMode::ClampToEdge,
    };
    (filter, edges)
}

pub(super) fn format(content: TextureContent, is_compressed: bool) -> wgpu::TextureFormat {
    use wgpu::TextureFormat as Format;
    match (content, is_compressed) {
        (TextureContent::Color | TextureContent::PremultipliedColor, true) => {
            Format::Bc7RgbaUnormSrgb
        }
        (TextureContent::Color | TextureContent::PremultipliedColor, false) => {
            Format::Rgba8UnormSrgb
        }
        (TextureContent::Normal | TextureContent::MetallicRoughness, true) => Format::Bc5RgUnorm,
        (TextureContent::Normal | TextureContent::MetallicRoughness, false) => Format::Rg8Unorm,
        (TextureContent::Occlusion, true) => Format::Bc4RUnorm,
        (TextureContent::Occlusion, false) => Format::R8Unorm,
    }
}

/// Makes a texture without contents, or returns the error if the memory is not enough for it.
fn make(
    device: &wgpu::Device,
    name: &str,
    source: &GpuTexture,
) -> Result<wgpu::Texture, wgpu::Error> {
    let format = format(source.content, source.is_compressed);
    let size = wgpu::Extent3d {
        width: source.width,
        height: source.height,
        depth_or_array_layers: 1,
    };
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some(name),
        size,
        mip_level_count: source.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // Nothing may be written into a texture that was not made: that is an error of another
    // kind, which ends the program.
    match pollster::block_on(memory.pop()) {
        Some(error) => Err(error),
        None => Ok(texture),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_assets::AssetId;

    // REQ-RND-026, criterion 2
    #[test]
    fn a_texture_that_does_not_fit_is_named_with_its_size() {
        let texture = GpuTexture {
            content: TextureContent::Color,
            is_compressed: false,
            width: 1000,
            height: 500,
            levels: vec![vec![0; 2_000_000]],
            average_color: [1.0; 3],
        };
        let error = wgpu::Error::OutOfMemory {
            source: "full".into(),
        };
        let message = does_not_fit("wall.png", &texture, &error);
        assert!(
            message.contains("'wall.png' (1000x500, 2.0 MB)"),
            "{message}"
        );
    }
    /// The picture is removed while a thread makes its texture, and is loaded again, under the
    /// same name and so with the same id, before the thread is done. The texture that arrives
    /// is the one of the picture, so nothing asks for it again.
    #[test]
    fn req_rnd_041_a_picture_that_comes_back_while_it_is_made_keeps_its_sampler() {
        let Some(gpu) = crate::render::test_gpu::headless(4, 4) else {
            return;
        };
        let settings = TextureSettings::default();
        let mut textures = Textures::new(&gpu.device, &gpu.queue, &settings);
        let id = TextureId::File(AssetId::new(1));
        let key = (id, TextureContent::Color);
        let pixel = GpuTexture {
            content: TextureContent::Color,
            is_compressed: false,
            width: 1,
            height: 1,
            levels: vec![vec![255; 4]],
            average_color: [1.0; 3],
        };
        textures.making.insert(key);
        textures.set_sampling(id, PictureSettings::default());

        textures.keep_only(|_| false);
        let taken = textures.take((id, "art.png"), &[TextureContent::Color], Ok(vec![pixel]));

        assert_eq!(taken, Ok(()));
        assert!(textures.view(id, TextureContent::Color).is_some());
        assert!(textures.sampled(id, TextureContent::Color).is_some());

        // With nothing that is made, the next removal forgets all of it.
        textures.keep_only(|_| false);
        assert!(textures.samplings.is_empty());
    }
}
