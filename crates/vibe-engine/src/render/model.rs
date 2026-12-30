//! Models: their meshes, and the parts that are drawn with the materials of their file.

use std::sync::Arc;

use glam::{Vec3, Vec4};
use vibe_assets::gpu_texture::TextureContent;
use vibe_assets::AssetId;
use vibe_assets::{AlphaMode, Model as ModelData, ModelMaterial};
use vibe_renderer::objects::SurfaceKind;
use vibe_renderer::work::WorkCounter;
use vibe_renderer::{GpuMesh, Material};

use super::copies::{Copies, Made};
use super::mesh_cache::{merge_by_material, MergedMesh};
use super::textures::{MaterialTextures, PictureSource, TextureId, Textures};
use crate::asset_loading::{Found, Named, Stores};

mod coat;
mod cutout;
mod glass;
mod ground;
mod images;
mod levels;
mod through;

use images::{material_textures, spread_normals, spread_pairs, used_images};
pub(super) use levels::ModelLevels;
pub(super) use through::Thin;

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
    /// The light that the part passes to its far side, if it is thin (REQ-RND-154).
    pub thin: through::Thin,
    /// Whether the file says that both sides are visible.
    pub double_sided: bool,
    /// The layers of ground of the material, if it has any (REQ-RND-167).
    pub ground: Option<ground::PartGround>,
}

/// What a thread makes of a model: its meshes, and what the file says about the material
/// of each.
pub(super) struct ModelCopies {
    meshes: Vec<GpuMesh>,
    sources: Vec<ModelMaterial>,
    levels: Option<ModelLevels>,
    /// The data that they are made from.
    scene: Arc<ModelData>,
}

/// Asks the threads for the copies of a model. `counter` counts their buffers towards the
/// frame that is drawn when they are made.
pub(super) fn request(
    copies: &mut Copies,
    device: &wgpu::Device,
    (id, file): (AssetId, &str),
    scene: Arc<ModelData>,
) {
    // One copy of a model is on its way at a time, so that each is shown when it is there.
    if copies.next_models.contains_key(&id) || !copies.models.insert(id) {
        return;
    }
    copies.stale_models.remove(&id);
    let (device, counter) = (device.clone(), WorkCounter::current());
    let made = move |file: &str, copies| Made::Model {
        id,
        file: file.to_owned(),
        copies,
    };
    let lost = made(file, Err("a mesh could not be prepared".to_string()));
    let file = file.to_owned();
    let work = move || made(&file, make_copies(&device, scene, counter.as_ref()));
    copies.makers.make(work, lost);
}

/// Makes the meshes of a model, one for each material that the file uses, in each level of
/// detail.
fn make_copies(
    device: &wgpu::Device,
    scene: Arc<ModelData>,
    counter: Option<&WorkCounter>,
) -> Result<ModelCopies, String> {
    let mut meshes = merge_by_material(&scene);
    meshes.retain(|_, mesh| !mesh.data.indices.is_empty());
    if meshes.is_empty() {
        return Err("the file contains no triangles".to_string());
    }
    let file_default = ModelMaterial::default();
    let source = |index: &Option<usize>| index.and_then(|index| scene.materials.get(index));
    let sources: Vec<ModelMaterial> = meshes
        .keys()
        .map(|(index, ..)| source(index).unwrap_or(&file_default).clone())
        .collect();

    let merged = meshes.iter();
    let merged = merged.map(|((_, first, end, _), mesh)| (*first..*end, mesh));
    let levels = ModelLevels::of(&scene, merged);

    // Preparing a mesh takes long, so each has a thread.
    let prepare_mesh = |mesh: &MergedMesh| {
        let _work = counter.map(WorkCounter::enter);
        mesh.on_gpu(device)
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
    Ok(ModelCopies {
        meshes,
        sources,
        levels,
        scene,
    })
}

/// A model, as the renderer keeps it for a handle (REQ-ASSET-004).
///
/// It is made from the model in the store, and no file is read for it. Threads make its
/// meshes once, one for each material that the file uses, and an entity with a `Material`
/// and one without draw the same meshes. The textures of the file are asked for when the
/// first entity without a `Material` draws the model.
///
/// All of it is made from the same data: the meshes, the materials and the textures. When a
/// game changes the model in its store, this copy stays as it is and is drawn until the
/// copy of the new data is there (REQ-ASSET-030).
pub(super) struct Model {
    id: AssetId,
    /// Which of the copies of models it is. Its own textures are known by it.
    number: u32,
    file: String,
    meshes: Arc<[GpuMesh]>,
    /// What the file says about the material of each mesh.
    sources: Vec<ModelMaterial>,
    levels: Option<ModelLevels>,
    /// The data that the meshes are made from, until the parts are made from it too.
    scene: Option<Arc<ModelData>>,
    parts: Option<Arc<[ModelPart]>>,
}

impl Model {
    /// The model with the copies that a thread made, as the copy with the number `number`.
    /// A model without triangles is reported here, once, and has no meshes.
    pub fn new(
        (id, number): (AssetId, u32),
        file: String,
        copies: Result<ModelCopies, String>,
    ) -> Self {
        let mut levels = None;
        let (meshes, sources, scene, parts) = match copies {
            Ok(made) => {
                levels = made.levels;
                (made.meshes.into(), made.sources, Some(made.scene), None)
            }
            Err(err) => {
                log::error!("Cannot draw the model '{file}': {err}");
                (Arc::from([]), Vec::new(), None, Some(Arc::from([])))
            }
        };
        Self {
            id,
            number,
            file,
            meshes,
            sources,
            levels,
            scene,
            parts,
        }
    }

    /// The handle of the model, and which of the copies of models this is.
    pub fn id(&self) -> (AssetId, u32) {
        (self.id, self.number)
    }

    /// Whether entities are drawn with the materials of its file.
    pub fn has_parts(&self) -> bool {
        self.parts.as_ref().is_some_and(|parts| !parts.is_empty())
    }

    /// Whether all of the copy is there: the meshes, and the textures of its file. It asks
    /// for the textures that are not.
    pub fn is_whole(
        &mut self,
        stores: Stores<'_>,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        self.parts(stores, textures, copies);
        self.parts.is_some()
    }

    /// The textures that its parts are drawn with.
    pub fn textures(&self) -> impl Iterator<Item = TextureId> + '_ {
        let parts = self.parts.iter().flat_map(|parts| parts.iter());
        parts.flat_map(|part| {
            let of_ground = part.ground.iter().flat_map(|ground| &ground.textures);
            part.textures
                .into_iter()
                .flatten()
                .chain(of_ground.copied())
        })
    }

    /// The levels of detail of the model, if it has any.
    pub fn levels(&self) -> Option<&ModelLevels> {
        self.levels.as_ref()
    }

    /// The meshes of the model, one for each material of the file in each level of detail.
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
        let Some(scene) = self.scene.clone() else {
            return Arc::new([]);
        };
        if self.ask_for_textures(stores, &scene, textures, copies) {
            return Arc::new([]);
        }
        self.scene = None;
        self.make_parts(stores, &scene, textures)
    }

    /// Asks the threads for the textures of the file that are not there. Returns whether
    /// the model waits for one.
    fn ask_for_textures(
        &self,
        stores: Stores<'_>,
        scene: &Arc<ModelData>,
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let materials: Vec<_> = self.sources.iter().collect();
        let mut waits = false;
        for (index, image) in used_images(scene, &materials) {
            let Some(source) = self.source(stores, scene, image.texture, copies, &mut waits) else {
                continue;
            };
            let place = self.texture_id(stores, scene, image.texture, index);
            let contents: Vec<_> = image.contents.iter().copied().collect();
            let name = texture_name(&self.file, index);
            textures.request(&mut copies.makers, (place, &name), &contents, source);
            waits |= waits_for(textures, copies, place, &contents);
        }
        for material in &materials {
            waits |= self.ask_for_glass(stores, scene, material, textures, copies);
            waits |= self.ask_for_coat(stores, scene, material, textures, copies);
        }
        for pair in spread_pairs(&materials) {
            waits |= self.ask_for_spread(stores, scene, pair, textures, copies);
        }
        for material in &materials {
            waits |= self.ask_for_cutout(stores, scene, material, textures, copies);
        }
        waits
    }

    /// Where the bytes of a texture of the file are. `None` while its picture is loaded,
    /// which sets `waits`, and when it could not be loaded, which the store has reported.
    fn source(
        &self,
        stores: Stores<'_>,
        scene: &Arc<ModelData>,
        texture: usize,
        copies: &mut Copies,
        waits: &mut bool,
    ) -> Option<PictureSource> {
        let Some(file) = stores.image_of(self.id, scene, texture) else {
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
        scene: &Arc<ModelData>,
        (roughness, normals): (usize, usize),
        textures: &mut Textures,
        copies: &mut Copies,
    ) -> bool {
        let Some((image, id)) = self.spread_id(stores, scene, (roughness, normals)) else {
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
        scene: &ModelData,
        textures: &mut Textures,
    ) -> Arc<[ModelPart]> {
        let sources = self.sources.iter();
        let grounds = sources.map(|source| self.ground(stores, scene, source, textures));
        let grounds: Vec<_> = grounds.collect();
        let textures = &*textures;
        let texture = |texture: usize, content, normals: Option<usize>| {
            let (image, id) = match normals {
                Some(normals) => self.spread_id(stores, scene, (texture, normals))?,
                None => {
                    let image = scene.textures.get(texture)?.image_index;
                    (image, self.texture_id(stores, scene, texture, image))
                }
            };
            let view = textures.view(id, content);
            view.map(|_| (texture_name(&self.file, image), id))
        };
        let parts = self.meshes.iter().zip(&self.sources).zip(grounds);
        let parts = parts.map(|((mesh, source), ground)| {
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
            let coat = self.coat_id(stores, scene, source).map(|(_, id)| id);
            let is_there = |id: &TextureId| textures.view(*id, TextureContent::Color).is_some();
            ids[4] = coat.filter(is_there).or(ids[4]);
            if let Some((name, id)) = self.cutout(stores, scene, source, textures) {
                ids[0] = Some(id);
                material.base_color_texture = Some(name);
            }
            let blend = source.alpha_mode == AlphaMode::Blend;
            ModelPart {
                mesh: mesh.clone(),
                kind: if factor == 0.0 {
                    surface_kind(source.alpha_mode)
                } else {
                    SurfaceKind::Transparent
                },
                glass: [factor, f32::from(!blend && factor != 0.0)],
                thin: through::of(source, ids[3].is_some()),
                double_sided: source.double_sided,
                ground,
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

impl Model {
    /// The image of a roughness texture, and the texture of its roughness with the spread
    /// of a normal map. `pair` holds the textures of both.
    fn spread_id(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        (roughness, normals): (usize, usize),
    ) -> Option<(usize, TextureId)> {
        let picture = |texture: usize| {
            let image = scene.textures.get(texture)?.image_index;
            Some((image, self.texture_id(stores, scene, texture, image)))
        };
        let ((image, roughness), (_, normals)) = (picture(roughness)?, picture(normals)?);
        Some((image, TextureId::spread(roughness, normals)?))
    }

    /// The picture of a texture of the model. A picture in a file of its own is the asset
    /// of that file, so a `Material` that names the same file shows the same texture. A
    /// picture inside the data of the model belongs to this copy.
    fn texture_id(
        &self,
        stores: Stores<'_>,
        scene: &ModelData,
        texture: usize,
        image: usize,
    ) -> TextureId {
        match stores.image_of(self.id, scene, texture) {
            Some(file) => TextureId::File(file),
            None => TextureId::InModel(self.id, self.number, image),
        }
    }
}

fn surface_kind(mode: AlphaMode) -> SurfaceKind {
    match mode {
        AlphaMode::Opaque => SurfaceKind::Opaque,
        AlphaMode::Mask { .. } => SurfaceKind::Masked,
        AlphaMode::Blend => SurfaceKind::Transparent,
    }
}

/// The name of a model's image among the textures.
fn texture_name(path: &str, image: usize) -> String {
    format!("{path}#image{image}")
}

/// Converts a material of a file. `luminance` is the luminance in cd/m² of an emissive value
/// of 1 in the file (REQ-RND-059). `texture` returns the name and the place of a texture that
/// could be loaded.
fn to_material(
    source: &ModelMaterial,
    luminance: f32,
    texture: impl Fn(usize, TextureContent, Option<usize>) -> Option<(String, TextureId)>,
) -> (Material, MaterialTextures) {
    let found = material_textures(source).map(|(index, content)| {
        let is_roughness = content == TextureContent::MetallicRoughness;
        let normals = spread_normals(source).filter(|_| is_roughness);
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
        clearcoat: source.clearcoat,
        clearcoat_roughness: source.clearcoat_roughness,
        emissive: Vec3::from(source.emissive),
        emissive_intensity: source.emissive_strength * luminance,
        normal_scale: source.normal_scale,
        ao_strength: source.occlusion_strength,
        alpha_cutoff: match source.alpha_mode {
            AlphaMode::Mask { cutoff } => Some(cutoff),
            AlphaMode::Opaque | AlphaMode::Blend => None,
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

#[cfg(test)]
mod tests;
