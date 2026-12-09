//! Models that are drawn with the materials of their file.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Instant;

use glam::{Vec3, Vec4};
use vibe_assets::gltf_loader::{GltfAlphaMode, GltfLoader, GltfMaterial, GltfScene};
use vibe_assets::gpu_texture::{GpuTexture, TextureContent, TextureImporter};
use vibe_renderer::objects::SurfaceKind;
use vibe_renderer::work::WorkCounter;
use vibe_renderer::{GpuMesh, Material};

use super::mesh_cache::merge_by_material;
use super::textures::Textures;

/// Everything in a model that uses the same material.
pub(super) struct ModelPart {
    pub mesh: GpuMesh,
    pub material: Material,
    /// How the part is drawn. The file says it, and not the material's alpha.
    pub kind: SurfaceKind,
    /// Whether the file says that both sides are visible.
    pub double_sided: bool,
}

/// Loads a model with one part for each material that it uses.
///
/// Its textures are added to the others under names that the materials of the
/// parts refer to. A texture that cannot be loaded is reported and left out.
pub(super) fn load_model_parts(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    path: &str,
    textures: &mut Textures,
) -> Result<Vec<ModelPart>, String> {
    let scene = GltfLoader::load_from_file(path).map_err(|err| err.to_string())?;
    let mut meshes = merge_by_material(&scene);
    meshes.retain(|_, mesh| !mesh.indices.is_empty());
    if meshes.is_empty() {
        return Err("the file contains no triangles".to_string());
    }

    let file_default = GltfMaterial::default();
    let sources: Vec<_> = meshes
        .keys()
        .map(|index| {
            index
                .and_then(|index| scene.materials.get(index))
                .unwrap_or(&file_default)
        })
        .collect();
    // Preparing the meshes takes long, too, so it happens next to the images. Its buffers
    // count towards the frame that loads the model.
    let counter = WorkCounter::current();
    let prepare_mesh = |mesh| {
        let _work = counter.as_ref().map(WorkCounter::enter);
        GpuMesh::from_mesh_data(device, mesh)
    };
    let gpu_meshes: Vec<GpuMesh> = std::thread::scope(|scope| {
        let threads: Vec<_> = meshes
            .values()
            .map(|mesh| scope.spawn(|| prepare_mesh(mesh)))
            .collect();
        load_textures(queue, path, &scene, &sources, textures);
        let join = |thread: std::thread::ScopedJoinHandle<'_, _>| thread.join();
        threads.into_iter().map(join).collect::<Result<_, _>>()
    })
    .map_err(|_| "a mesh could not be prepared".to_string())?;

    Ok(gpu_meshes
        .into_iter()
        .zip(sources)
        .map(|(mesh, source)| ModelPart {
            mesh,
            kind: surface_kind(source.alpha_mode),
            double_sided: source.double_sided,
            material: to_material(source, |texture, content| {
                let image = scene.textures.get(texture)?.image_index;
                let name = texture_name(path, image);
                textures.view(&name, content).map(|_| name)
            }),
        })
        .collect())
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

/// Converts a material of a file. `texture` returns the name of a texture that
/// could be loaded.
fn to_material(
    source: &GltfMaterial,
    texture: impl Fn(usize, TextureContent) -> Option<String>,
) -> Material {
    let [base_color, metallic_roughness, normal, emissive, occlusion] = material_textures(source)
        .map(|(index, content)| index.and_then(|index| texture(index, content)));
    Material {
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
    }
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
    queue: &wgpu::Queue,
    path: &str,
    scene: &GltfScene,
    materials: &[&GltfMaterial],
    textures: &mut Textures,
) {
    let start = Instant::now();
    let images: Vec<_> = used_images(scene, materials).into_iter().collect();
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
                    let prepare = || prepare(importer, &name, scene, image);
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
                        textures.add(&texture_name(path, index), image);
                    }
                }
                Err(err) => log::warn!("Failed to load image {index} of model '{path}': {err}"),
            }
            // Uploads wait in memory until something is submitted.
            queue.submit([]);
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
    name: &str,
    scene: &GltfScene,
    image: &ImageUse,
) -> Result<Vec<GpuTexture>, String> {
    let contents: Vec<_> = image.contents.iter().copied().collect();
    let source = scene.textures[image.texture].encoded();
    source
        .and_then(|source| importer.import(name, &source, &contents))
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests;
