//! Models: their meshes, and the parts that are drawn with the materials of their file.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::{Vec3, Vec4};
use vibe_assets::gltf_loader::{GltfAlphaMode, GltfMaterial, GltfScene};
use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::AssetId;
use vibe_renderer::objects::SurfaceKind;
use vibe_renderer::work::WorkCounter;
use vibe_renderer::{GpuMesh, Material};

use super::copies::{Copies, Made};
use super::mesh_cache::merge_by_material;
use super::textures::{MaterialTextures, PictureSource, TextureId, Textures};
use crate::asset_loading::{Found, Named, Stores};

mod glass;

/// Everything in a model that uses the same material.
pub(super) struct ModelPart {
    pub mesh: GpuMesh,
    pub material: Material,
    /// The textures of the material among the textures of the renderer.
    pub textures: MaterialTextures,
    /// How the part is drawn. The file says it, and not the material's alpha.
    pub kind: SurfaceKind,
    /// Transmission (negative with a map) and full coverage after the cutoff (ADR-0154).
    pub glass: [f32; 2],
    /// Whether the file says that both sides are visible.
    pub double_sided: bool,
}

/// What a thread makes of a model: its meshes, and what the file says about the material
/// of each.
pub(super) struct ModelCopies {
    meshes: Vec<GpuMesh>,
    sources: Vec<GltfMaterial>,
}

/// Asks the threads for the copies of a model. `counter` counts their buffers towards the
/// frame that is drawn when they are made.
pub(super) fn request(
    copies: &mut Copies,
    device: &wgpu::Device,
    (id, file): (AssetId, &str),
    scene: Arc<GltfScene>,
) {
    if !copies.models.insert(id) {
        return;
    }
    let (device, counter) = (device.clone(), WorkCounter::current());
    let made = move |file: &str, copies| Made::Model {
        id,
        file: file.to_owned(),
        copies,
    };
    let lost = made(file, Err("a mesh could not be prepared".to_string()));
    let file = file.to_owned();
    let work = move || made(&file, make_copies(&device, &scene, counter.as_ref()));
    copies.makers.make(work, lost);
}

/// Makes the meshes of a model, one for each material that the file uses.
fn make_copies(
    device: &wgpu::Device,
    scene: &GltfScene,
    counter: Option<&WorkCounter>,
) -> Result<ModelCopies, String> {
    let mut meshes = merge_by_material(scene);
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

    // Preparing a mesh takes long, so each has a thread.
    let prepare_mesh = |mesh| {
        let _work = counter.map(WorkCounter::enter);
        GpuMesh::from_mesh_data(device, mesh)
    };
    let meshes: Vec<GpuMesh> = std::thread::scope(|scope| {
        let threads: Vec<_> = meshes
            .values()
            .map(|mesh| scope.spawn(|| prepare_mesh(mesh)))
            .collect();
        let join = |thread: std::thread::ScopedJoinHandle<'_, _>| thread.join();
        threads.into_iter().map(join).collect::<Result<_, _>>()
    })
    .map_err(|_| "a mesh could not be prepared".to_string())?;
    Ok(ModelCopies { meshes, sources })
}

/// A model, as the renderer keeps it for a handle (REQ-ASSET-004).
///
/// It is made from the model in the store, and no file is read for it. Threads make its
/// meshes once, one for each material that the file uses, and an entity with a `Material`
/// and one without draw the same meshes. The textures of the file are asked for when the
/// first entity without a `Material` draws the model.
pub(super) struct Model {
    id: AssetId,
    file: String,
    meshes: Arc<[GpuMesh]>,
    /// What the file says about the material of each mesh.
    sources: Vec<GltfMaterial>,
    parts: Option<Arc<[ModelPart]>>,
}

impl Model {
    /// The model with the copies that a thread made. A model without triangles is reported
    /// here, once, and has no meshes.
    pub fn new(id: AssetId, file: String, copies: Result<ModelCopies, String>) -> Self {
        let (meshes, sources, parts) = match copies {
            Ok(copies) => (copies.meshes.into(), copies.sources, None),
            Err(err) => {
                log::error!("Cannot draw the model '{file}': {err}");
                (Arc::from([]), Vec::new(), Some(Arc::from([])))
            }
        };
        Self {
            id,
            file,
            meshes,
            sources,
            parts,
        }
    }

    /// The meshes of the model, one for each material of the file.
    pub fn meshes(&self) -> Arc<[GpuMesh]> {
        Arc::clone(&self.meshes)
    }

    /// Whether no mesh could be made, because the file has no triangles or the GPU no memory.
    pub fn is_broken(&self) -> bool {
        self.meshes.is_empty()
    }

    /// The parts of the model with the materials of its file. The textures of the file are
    /// asked for at the first call, and the model has no parts until all of them are made.
    /// One that cannot be made is reported and left out.
    pub fn parts(
        &mut self,
        stores: Stores<'_>,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> Arc<[ModelPart]> {
        if let Some(parts) = &self.parts {
            return Arc::clone(parts);
        }
        let Some(scene) = stores.shared_model(self.id) else {
            return Arc::new([]);
        };
        if self.ask_for_textures(stores, &scene, textures, copies) {
            return Arc::new([]);
        }
        self.make_parts(stores, &scene, textures)
    }

    /// Asks the threads for the textures of the file that are not there. Returns whether
    /// the model waits for one.
    fn ask_for_textures(
        &self,
        stores: Stores<'_>,
        scene: &Arc<GltfScene>,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let materials: Vec<_> = self.sources.iter().collect();
        let mut waits = false;
        for (index, image) in used_images(scene, &materials) {
            let Some(source) = self.source(stores, scene, image.texture, copies, &mut waits) else {
                continue;
            };
            let place = texture_id(stores, self.id, image.texture, index);
            let contents: Vec<_> = image.contents.iter().copied().collect();
            let name = texture_name(&self.file, index);
            textures.request(&mut copies.makers, (place, &name), &contents, source);
            waits |= waits_for(textures, copies, place, &contents);
        }
        for material in &materials {
            waits |= self.ask_for_glass(stores, scene, material, textures, copies);
        }
        for pair in spread_pairs(&materials) {
            waits |= self.ask_for_spread(stores, scene, pair, textures, copies);
        }
        waits
    }

    /// Where the bytes of a texture of the file are. `None` while its picture is loaded,
    /// which sets `waits`, and when it could not be loaded, which the store has reported.
    fn source(
        &self,
        stores: Stores<'_>,
        scene: &Arc<GltfScene>,
        texture: usize,
        copies: &mut Copies,
        waits: &mut bool,
    ) -> Option<PictureSource> {
        let Some(file) = stores.image_of(self.id, texture) else {
            return Some(PictureSource::InModel(Arc::clone(scene), texture));
        };
        match stores.image(file) {
            Found::Loaded(picture) => Some(PictureSource::File(picture.clone())),
            Found::Failed => None,
            Found::Waiting => {
                copies.waits.for_asset(Named::Image(file));
                *waits = true;
                None
            }
        }
    }

    /// Asks the threads for the roughness of a material with the spread of its normal map
    /// (ADR-0098). `pair` holds the textures of both. Returns whether the model waits for it.
    fn ask_for_spread(
        &self,
        stores: Stores<'_>,
        scene: &Arc<GltfScene>,
        (roughness, normals): (usize, usize),
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let Some((image, id)) = spread_id(stores, self.id, scene, (roughness, normals)) else {
            return false;
        };
        let mut waits = false;
        let roughness = self.source(stores, scene, roughness, copies, &mut waits);
        let normals = self.source(stores, scene, normals, copies, &mut waits);
        let (Some(roughness), Some(normals)) = (roughness, normals) else {
            return waits;
        };
        let name = texture_name(&self.file, image);
        textures.request_spread(&mut copies.makers, (id, &name), roughness, normals);
        waits_for(textures, copies, id, &[TextureContent::MetallicRoughness])
    }

    /// Makes the parts from the meshes and the textures that could be made.
    fn make_parts(
        &mut self,
        stores: Stores<'_>,
        scene: &GltfScene,
        textures: &Textures,
    ) -> Arc<[ModelPart]> {
        let texture = |texture: usize, content, normals: Option<usize>| {
            let (image, id) = match normals {
                Some(normals) => spread_id(stores, self.id, scene, (texture, normals))?,
                None => {
                    let image = scene.textures.get(texture)?.image_index;
                    (image, texture_id(stores, self.id, texture, image))
                }
            };
            let view = textures.view(id, content);
            view.map(|_| (texture_name(&self.file, image), id))
        };
        let parts = self.meshes.iter().zip(&self.sources).map(|(mesh, source)| {
            let (mut material, mut ids) = to_material(source, scene.emissive_luminance, &texture);
            let mut factor = source.transmission.clamp(0.0, 1.0);
            if let Some((image, id)) = self
                .glass_id(stores, scene, source)
                .filter(|(_, id)| textures.view(*id, TextureContent::Color).is_some())
            {
                ids[3] = Some(id);
                material.emissive_texture = Some(texture_name(&self.file, image));
                factor = -factor;
            }
            let blend = source.alpha_mode == GltfAlphaMode::Blend;
            ModelPart {
                mesh: mesh.clone(),
                kind: if factor == 0.0 {
                    surface_kind(source.alpha_mode)
                } else {
                    SurfaceKind::Transparent
                },
                glass: [factor, f32::from(!blend && factor != 0.0)],
                double_sided: source.double_sided,
                material,
                textures: ids,
            }
        });
        let parts: Arc<[ModelPart]> = parts.collect();
        self.parts = Some(Arc::clone(&parts));
        parts
    }
}

/// Whether a thread makes one of the textures, so that the frame waits for it.
fn waits_for(
    textures: &Textures,
    copies: &mut Copies,
    id: TextureId,
    contents: &[TextureContent],
) -> bool {
    let is_making = contents
        .iter()
        .any(|content| textures.is_making(id, *content));
    if is_making {
        copies.waits.for_copy();
    }
    is_making
}

/// The roughness texture and the normal map of each material that has both, once each.
fn spread_pairs(materials: &[&GltfMaterial]) -> BTreeSet<(usize, usize)> {
    let pair = |material: &&GltfMaterial| {
        Some((
            material.metallic_roughness_texture_index?,
            material.normal_texture_index?,
        ))
    };
    materials.iter().filter_map(pair).collect()
}

/// The image of a roughness texture, and the texture of its roughness with the spread of a
/// normal map. `pair` holds the textures of both.
fn spread_id(
    stores: Stores<'_>,
    model: AssetId,
    scene: &GltfScene,
    (roughness, normals): (usize, usize),
) -> Option<(usize, TextureId)> {
    let picture = |texture: usize| {
        let image = scene.textures.get(texture)?.image_index;
        Some((image, texture_id(stores, model, texture, image)))
    };
    let ((image, roughness), (_, normals)) = (picture(roughness)?, picture(normals)?);
    Some((image, TextureId::spread(roughness, normals)?))
}

/// The picture of a texture of a model. A picture in a file of its own is the asset of that
/// file, so a `Material` that names the same file shows the same texture.
fn texture_id(stores: Stores<'_>, model: AssetId, texture: usize, image: usize) -> TextureId {
    match stores.image_of(model, texture) {
        Some(file) => TextureId::File(file),
        None => TextureId::InModel(model, image),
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

/// Converts a material of a file. `luminance` is the luminance in cd/m² of an emissive value
/// of 1 in the file (REQ-RND-059). `texture` returns the name and the place of a texture that
/// could be loaded.
fn to_material(
    source: &GltfMaterial,
    luminance: f32,
    texture: impl Fn(usize, TextureContent, Option<usize>) -> Option<(String, TextureId)>,
) -> (Material, MaterialTextures) {
    let found = material_textures(source).map(|(index, content)| {
        let is_roughness = content == TextureContent::MetallicRoughness;
        let normals = source.normal_texture_index.filter(|_| is_roughness);
        index.and_then(|index| texture(index, content, normals))
    });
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
        emissive_intensity: source.emissive_strength * luminance,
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

/// Collects the images that materials use, by their index in the file.
fn used_images(scene: &GltfScene, materials: &[&GltfMaterial]) -> BTreeMap<usize, ImageUse> {
    let mut images = BTreeMap::new();
    // The roughness of a material with a normal map is made with it, see `spread_pairs`.
    let plain = |material: &&&GltfMaterial| {
        let has_normals = material.normal_texture_index.is_some();
        material_textures(material)
            .into_iter()
            .filter(move |(_, content)| {
                !has_normals || *content != TextureContent::MetallicRoughness
            })
    };
    for (index, content) in materials.iter().flat_map(|m| plain(&m)) {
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

#[cfg(test)]
mod tests;
