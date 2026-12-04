//! Models that are drawn with the materials of their file.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{Vec3, Vec4};
use vibe_assets::gltf_loader::{GltfAlphaMode, GltfLoader, GltfMaterial, GltfScene};
use vibe_renderer::objects::SurfaceKind;
use vibe_renderer::{GpuMesh, Material};

use super::mesh_cache::merge_by_material;
use super::texture_upload::MipmappedImage;

/// Textures by path, as [`RenderState`](super::RenderState) keeps them.
type TextureCache = HashMap<String, (wgpu::Texture, wgpu::TextureView)>;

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
/// Its textures are added to the cache under names that the materials of the
/// parts refer to. A texture that cannot be loaded is reported and left out.
pub(super) fn load_model_parts(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    path: &str,
    textures: &mut TextureCache,
    colors: &mut HashMap<String, Vec3>,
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
    // Preparing the meshes takes long, too, so it happens next to the images.
    let gpu_meshes: Vec<GpuMesh> = std::thread::scope(|scope| {
        let threads: Vec<_> = meshes
            .values()
            .map(|mesh| scope.spawn(|| GpuMesh::from_mesh_data(device, mesh)))
            .collect();
        load_textures(device, queue, path, &scene, &sources, textures, colors);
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
            material: to_material(source, |texture, is_srgb| {
                let image = scene.textures.get(texture)?.image_index;
                Some(texture_name(path, image, is_srgb)).filter(|name| textures.contains_key(name))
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

/// The name of a model's image in the texture cache. An image that is used for
/// colours and for other data becomes two textures.
fn texture_name(path: &str, image: usize, is_srgb: bool) -> String {
    let kind = if is_srgb { "colour" } else { "data" };
    format!("{path}#image{image}-{kind}")
}

/// The textures of a material, and whether they hold colours.
fn material_textures(material: &GltfMaterial) -> [(Option<usize>, bool); 5] {
    [
        (material.base_color_texture_index, true),
        (material.metallic_roughness_texture_index, false),
        (material.normal_texture_index, false),
        (material.emissive_texture_index, true),
        (material.occlusion_texture_index, false),
    ]
}

/// Converts a material of a file. `texture` returns the name of a texture that
/// could be loaded.
fn to_material(source: &GltfMaterial, texture: impl Fn(usize, bool) -> Option<String>) -> Material {
    let [base_color, metallic_roughness, normal, emissive, occlusion] = material_textures(source)
        .map(|(index, is_srgb)| index.and_then(|index| texture(index, is_srgb)));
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
    /// Whether it is used for colours, for other data, or for both.
    is_srgb: BTreeSet<bool>,
}

/// Loads the images of the given materials into the cache.
///
/// Decoding is much slower than everything else, so it uses all processor
/// cores. Only one batch of images is in memory at a time.
fn load_textures(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    path: &str,
    scene: &GltfScene,
    materials: &[&GltfMaterial],
    textures: &mut TextureCache,
    colors: &mut HashMap<String, Vec3>,
) {
    let images: Vec<_> = used_images(scene, materials).into_iter().collect();
    let batch_size = std::thread::available_parallelism().map_or(4, usize::from);
    for batch in images.chunks(batch_size) {
        let decoded: Vec<_> = std::thread::scope(|scope| {
            let threads: Vec<_> = batch
                .iter()
                .map(|(_, image)| scope.spawn(|| decode(scene, image)))
                .collect();
            threads
                .into_iter()
                .map(|thread| {
                    thread
                        .join()
                        .unwrap_or_else(|_| Err("the decoder failed".to_string()))
                })
                .collect()
        });
        for ((index, _), result) in batch.iter().zip(decoded) {
            match result {
                Ok(levels) => {
                    for (is_srgb, image) in levels {
                        let name = texture_name(path, *index, is_srgb);
                        colors.insert(name.clone(), image.average_color());
                        let texture = image.upload(device, queue, &name);
                        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                        textures.insert(name, (texture, view));
                    }
                }
                Err(err) => log::warn!("Failed to load image {index} of model '{path}': {err}"),
            }
        }
        // Uploads wait in memory until something is submitted.
        queue.submit([]);
    }
}

/// Collects the images that materials use, by their index in the file.
fn used_images(scene: &GltfScene, materials: &[&GltfMaterial]) -> BTreeMap<usize, ImageUse> {
    let mut images = BTreeMap::new();
    for (index, is_srgb) in materials.iter().flat_map(|m| material_textures(m)) {
        let Some((index, texture)) = index.and_then(|i| Some((i, scene.textures.get(i)?))) else {
            continue;
        };
        images
            .entry(texture.image_index)
            .or_insert_with(|| ImageUse {
                texture: index,
                is_srgb: BTreeSet::new(),
            })
            .is_srgb
            .insert(is_srgb);
    }
    images
}

/// Decodes an image and creates its mipmaps, once for each kind of use.
fn decode(scene: &GltfScene, image: &ImageUse) -> Result<Vec<(bool, MipmappedImage)>, String> {
    let decoded = scene.textures[image.texture]
        .decode()
        .map_err(|err| err.to_string())?;
    Ok(image
        .is_srgb
        .iter()
        .map(|&is_srgb| {
            let levels = MipmappedImage::new(decoded.size(), decoded.data(), is_srgb);
            (is_srgb, levels)
        })
        .collect())
}

#[cfg(test)]
mod tests;
