//! Models: their meshes, and the parts that are drawn with the materials of their file.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use glam::{Vec3, Vec4};
use vibe_assets::gltf_loader::{GltfAlphaMode, GltfLoader, GltfMaterial, GltfScene};
use vibe_assets::gpu_texture::{GpuTexture, TextureContent, TextureImporter};
use vibe_assets::{AssetId, AssetReader};
use vibe_renderer::objects::SurfaceKind;
use vibe_renderer::work::WorkCounter;
use vibe_renderer::{GpuMesh, Material};

use super::mesh_cache::merge_by_material;
use super::textures::{MaterialTextures, TextureId, Textures};

/// Everything in a model that uses the same material.
pub(super) struct ModelPart {
    pub mesh: GpuMesh,
    pub material: Material,
    /// The textures of the material among the textures of the renderer.
    pub textures: MaterialTextures,
    /// How the part is drawn. The file says it, and not the material's alpha.
    pub kind: SurfaceKind,
    /// Whether the file says that both sides are visible.
    pub double_sided: bool,
}

/// What a model is loaded with.
pub(super) struct Loading<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    /// Reads the file of the model, and the files that it names.
    pub reader: &'a AssetReader,
}

/// A model, as the renderer keeps it for a handle (REQ-ASSET-004).
///
/// Its file is read once. Its meshes are made once, one for each material that the file
/// uses, and an entity with a `Material` and one without draw the same meshes. The textures
/// of the file are made when the first entity without a `Material` draws the model.
pub(super) struct Model {
    id: AssetId,
    file: String,
    meshes: Arc<[GpuMesh]>,
    /// What the file says about the material of each mesh.
    sources: Vec<GltfMaterial>,
    /// The materials and images of the file, until the parts are made from them.
    scene: Option<GltfScene>,
    parts: Option<Arc<[ModelPart]>>,
}

impl Model {
    /// Loads a model. With `textures`, its parts are made at once, next to its meshes.
    ///
    /// A model that cannot be loaded is reported here, once, and has no meshes.
    pub fn load(
        with: &Loading<'_>,
        id: AssetId,
        file: &str,
        textures: Option<&mut Textures>,
    ) -> Self {
        Self::read(with, id, file, textures).unwrap_or_else(|err| {
            log::error!("Failed to load model '{file}': {err}");
            Self {
                id,
                file: file.to_owned(),
                meshes: Arc::new([]),
                sources: Vec::new(),
                scene: None,
                parts: Some(Arc::new([])),
            }
        })
    }

    fn read(
        with: &Loading<'_>,
        id: AssetId,
        file: &str,
        mut textures: Option<&mut Textures>,
    ) -> Result<Self, String> {
        let mut scene = GltfLoader::load_with(with.reader, file).map_err(|err| err.to_string())?;
        let mut meshes = merge_by_material(&scene);
        meshes.retain(|_, mesh| !mesh.indices.is_empty());
        if meshes.is_empty() {
            return Err("the file contains no triangles".to_string());
        }
        let file_default = GltfMaterial::default();
        let source = |index: &Option<usize>| index.and_then(|index| scene.materials.get(index));
        let sources: Vec<GltfMaterial> = meshes
            .keys()
            .map(|index| source(index).unwrap_or(&file_default).clone())
            .collect();
        // The mesh data of the file is in `meshes` now.
        scene.meshes.clear();
        scene.nodes.clear();

        // Preparing the meshes takes long, too, so it happens next to the images. Its buffers
        // count towards the frame that loads the model.
        let counter = WorkCounter::current();
        let prepare_mesh = |mesh| {
            let _work = counter.as_ref().map(WorkCounter::enter);
            GpuMesh::from_mesh_data(with.device, mesh)
        };
        let gpu_meshes: Vec<GpuMesh> = std::thread::scope(|scope| {
            let threads: Vec<_> = meshes
                .values()
                .map(|mesh| scope.spawn(|| prepare_mesh(mesh)))
                .collect();
            if let Some(textures) = textures.as_deref_mut() {
                load_textures(with, (id, file), &scene, &sources, textures);
            }
            let join = |thread: std::thread::ScopedJoinHandle<'_, _>| thread.join();
            threads.into_iter().map(join).collect::<Result<_, _>>()
        })
        .map_err(|_| "a mesh could not be prepared".to_string())?;

        let mut model = Self {
            id,
            file: file.to_owned(),
            meshes: gpu_meshes.into(),
            sources,
            scene: Some(scene),
            parts: None,
        };
        if let Some(textures) = textures {
            model.make_parts(textures);
        }
        Ok(model)
    }

    /// The meshes of the model, one for each material of the file.
    pub fn meshes(&self) -> Arc<[GpuMesh]> {
        Arc::clone(&self.meshes)
    }

    /// The parts of the model with the materials of its file. The textures of the file are
    /// added to the others at the first call. One that cannot be loaded is reported and left
    /// out.
    pub fn parts(&mut self, with: &Loading<'_>, textures: &mut Textures) -> Arc<[ModelPart]> {
        if let Some(parts) = &self.parts {
            return Arc::clone(parts);
        }
        if let Some(scene) = &self.scene {
            load_textures(with, (self.id, &self.file), scene, &self.sources, textures);
        }
        self.make_parts(textures)
    }

    /// Makes the parts from the meshes and the textures that could be loaded.
    fn make_parts(&mut self, textures: &Textures) -> Arc<[ModelPart]> {
        let scene = self.scene.take();
        let texture = |texture: usize, content| {
            let image = scene.as_ref()?.textures.get(texture)?.image_index;
            let id = TextureId::InModel(self.id, image);
            let view = textures.view(id, content);
            view.map(|_| (texture_name(&self.file, image), id))
        };
        let parts = self.meshes.iter().zip(&self.sources).map(|(mesh, source)| {
            let (material, textures) = to_material(source, &texture);
            ModelPart {
                mesh: mesh.clone(),
                kind: surface_kind(source.alpha_mode),
                double_sided: source.double_sided,
                material,
                textures,
            }
        });
        let parts: Arc<[ModelPart]> = parts.collect();
        self.parts = Some(Arc::clone(&parts));
        parts
    }
}

fn surface_kind(mode: GltfAlphaMode) -> SurfaceKind {
    match mode {
        GltfAlphaMode::Opaque => SurfaceKind::Opaque,
        GltfAlphaMode::Mask { .. } => SurfaceKind::Masked,
        GltfAlphaMode::Blend => SurfaceKind::Transparent,
    }
}

/// The name of a model's image among the textures.
fn texture_name(path: &str, image: usize) -> String {
    format!("{path}#image{image}")
}

/// The textures of a material, and what they hold.
fn material_textures(material: &GltfMaterial) -> [(Option<usize>, TextureContent); 5] {
    [
        (material.base_color_texture_index, TextureContent::Color),
        (
            material.metallic_roughness_texture_index,
            TextureContent::MetallicRoughness,
        ),
        (material.normal_texture_index, TextureContent::Normal),
        (material.emissive_texture_index, TextureContent::Color),
        (material.occlusion_texture_index, TextureContent::Occlusion),
    ]
}

/// Converts a material of a file. `texture` returns the name and the place of a texture
/// that could be loaded.
fn to_material(
    source: &GltfMaterial,
    texture: impl Fn(usize, TextureContent) -> Option<(String, TextureId)>,
) -> (Material, MaterialTextures) {
    let found = material_textures(source)
        .map(|(index, content)| index.and_then(|index| texture(index, content)));
    let ids = found
        .each_ref()
        .map(|found| found.as_ref().map(|(_, id)| *id));
    let [base_color, metallic_roughness, normal, emissive, occlusion] =
        found.map(|found| found.map(|(name, _)| name));
    let material = Material {
        base_color: Vec4::from(source.base_color),
        metallic: source.metallic,
        roughness: source.roughness,
        emissive: Vec3::from(source.emissive),
        emissive_intensity: 1.0,
        normal_scale: source.normal_scale,
        ao_strength: source.occlusion_strength,
        alpha_cutoff: match source.alpha_mode {
            GltfAlphaMode::Mask { cutoff } => Some(cutoff),
            GltfAlphaMode::Opaque | GltfAlphaMode::Blend => None,
        },
        base_color_texture: base_color,
        metallic_roughness_texture: metallic_roughness,
        normal_texture: normal,
        emissive_texture: emissive,
        ao_texture: occlusion,
        ..Default::default()
    };
    (material, ids)
}

/// An image that has to be loaded.
struct ImageUse {
    /// A texture that shows the image.
    texture: usize,
    /// What the image is used for. It becomes a texture for each.
    contents: BTreeSet<TextureContent>,
}

/// Loads the images of the given materials.
///
/// Preparing them is much slower than everything else, so it uses all processor
/// cores. Each image is sent to the GPU as soon as it is ready, and only a few wait for
/// that, which limits the memory.
fn load_textures(
    with: &Loading<'_>,
    (id, path): (AssetId, &str),
    scene: &GltfScene,
    materials: &[GltfMaterial],
    textures: &mut Textures,
) {
    let start = Instant::now();
    let materials: Vec<_> = materials.iter().collect();
    let images: Vec<_> = used_images(scene, &materials).into_iter().collect();
    let reader = with.reader;
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let importer = textures.importer();
    let next = AtomicUsize::new(0);
    let (sender, ready) = mpsc::sync_channel(2);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(images.len()) {
            let (sender, images, importer, next) = (sender.clone(), &images, &importer, &next);
            scope.spawn(move || {
                while let Some((index, image)) = images.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = texture_name(path, *index);
                    // A decoder that panics costs one image, and not the program.
                    let prepare = || prepare(importer, reader, &name, scene, image);
                    let result = catch_unwind(AssertUnwindSafe(prepare))
                        .unwrap_or_else(|_| Err("the image could not be prepared".to_string()));
                    if sender.send((*index, result)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(sender);
        for (index, result) in ready {
            match result {
                Ok(images) => {
                    for image in &images {
                        let place = TextureId::InModel(id, index);
                        textures.add(place, &texture_name(path, index), image);
                    }
                }
                Err(err) => log::warn!("Failed to load image {index} of model '{path}': {err}"),
            }
            // Uploads wait in memory until something is submitted.
            with.queue.submit([]);
        }
    });
    textures.add_time(start.elapsed());
}

/// Collects the images that materials use, by their index in the file.
fn used_images(scene: &GltfScene, materials: &[&GltfMaterial]) -> BTreeMap<usize, ImageUse> {
    let mut images = BTreeMap::new();
    for (index, content) in materials.iter().flat_map(|m| material_textures(m)) {
        let Some((index, texture)) = index.and_then(|i| Some((i, scene.textures.get(i)?))) else {
            continue;
        };
        images
            .entry(texture.image_index)
            .or_insert_with(|| ImageUse {
                texture: index,
                contents: BTreeSet::new(),
            })
            .contents
            .insert(content);
    }
    images
}

/// Makes the textures of an image, one for each use.
fn prepare(
    importer: &TextureImporter,
    reader: &AssetReader,
    name: &str,
    scene: &GltfScene,
    image: &ImageUse,
) -> Result<Vec<GpuTexture>, String> {
    let contents: Vec<_> = image.contents.iter().copied().collect();
    let source = scene.textures[image.texture].encoded_with(reader);
    source
        .and_then(|source| importer.import(name, &source, &contents))
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests;
