//! The handles of the assets that an entity names (REQ-ASSET-003).
//!
//! A game writes the path of a model, a texture or a sky picture as text, in `Mesh`,
//! `Material` and `Skybox`. For each of them the engine keeps a second component on the same
//! entity, with the handles of the assets that the text names. A game reads it and never
//! writes it. The pattern is that of `Transform` and `GlobalTransform`.

use vibe_assets::{AssetNames, GltfScene, Handle, HdrImage, Texture};
use vibe_core::ecs::SystemOrder;
use vibe_core::ecs::{
    Changed, Commands, Component, Entity, Query, RemovedComponents, ResMut, With, Without,
};
use vibe_core::{App, Phase, Plugin};
use vibe_renderer::{Material, Mesh, MeshSource, Skybox};

/// The handle of the model that the `Mesh` of an entity names.
///
/// An entity has it from the frame in which its `Mesh` names a model. A `Mesh` of a
/// primitive shape has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshAssets {
    model: Handle<GltfScene>,
}
vibe_core::component!(MeshAssets);

impl MeshAssets {
    /// The model.
    #[must_use]
    pub fn model(&self) -> Handle<GltfScene> {
        self.model
    }
}

/// The handles of the textures that the `Material` of an entity names.
///
/// A texture that the material does not name has no handle. A material that names no
/// texture has no `MaterialAssets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialAssets {
    base_color: Option<Handle<Texture>>,
    metallic_roughness: Option<Handle<Texture>>,
    normal: Option<Handle<Texture>>,
    emissive: Option<Handle<Texture>>,
    ao: Option<Handle<Texture>>,
}
vibe_core::component!(MaterialAssets);

impl MaterialAssets {
    /// The texture of `Material::base_color_texture`.
    #[must_use]
    pub fn base_color(&self) -> Option<Handle<Texture>> {
        self.base_color
    }

    /// The texture of `Material::metallic_roughness_texture`.
    #[must_use]
    pub fn metallic_roughness(&self) -> Option<Handle<Texture>> {
        self.metallic_roughness
    }

    /// The texture of `Material::normal_texture`.
    #[must_use]
    pub fn normal(&self) -> Option<Handle<Texture>> {
        self.normal
    }

    /// The texture of `Material::emissive_texture`.
    #[must_use]
    pub fn emissive(&self) -> Option<Handle<Texture>> {
        self.emissive
    }

    /// The texture of `Material::ao_texture`.
    #[must_use]
    pub fn ao(&self) -> Option<Handle<Texture>> {
        self.ao
    }
}

/// The handle of the picture that the `Skybox` of an entity names.
///
/// A sky without a picture has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyboxAssets {
    picture: Handle<HdrImage>,
}
vibe_core::component!(SkyboxAssets);

impl SkyboxAssets {
    /// The picture.
    #[must_use]
    pub fn picture(&self) -> Handle<HdrImage> {
        self.picture
    }
}

/// A component that names assets by text.
trait NamesAssets: Component {
    /// The component with the handles.
    type Handles: Component + PartialEq;

    /// The handles of the names in the component, or `None` when it names no asset.
    fn handles(&self, names: &mut AssetNames) -> Option<Self::Handles>;
}

impl NamesAssets for Mesh {
    type Handles = MeshAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<MeshAssets> {
        match &self.source {
            MeshSource::Asset(path) => Some(MeshAssets {
                model: names.handle(path),
            }),
            MeshSource::Primitive(_) => None,
        }
    }
}

impl NamesAssets for Material {
    type Handles = MaterialAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<MaterialAssets> {
        let mut handle = |path: &Option<String>| path.as_deref().map(|path| names.handle(path));
        let handles = MaterialAssets {
            base_color: handle(&self.base_color_texture),
            metallic_roughness: handle(&self.metallic_roughness_texture),
            normal: handle(&self.normal_texture),
            emissive: handle(&self.emissive_texture),
            ao: handle(&self.ao_texture),
        };
        let none = MaterialAssets {
            base_color: None,
            metallic_roughness: None,
            normal: None,
            emissive: None,
            ao: None,
        };
        (handles != none).then_some(handles)
    }
}

impl NamesAssets for Skybox {
    type Handles = SkyboxAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<SkyboxAssets> {
        let picture = names.handle(self.picture.as_deref()?);
        Some(SkyboxAssets { picture })
    }
}

/// Keeps the handle component of every entity in step with the component that names assets.
///
/// It looks only at entities whose component was added, changed or removed, and writes only
/// where the handles differ.
fn derive_handles<T: NamesAssets>(
    mut names: ResMut<AssetNames>,
    changed: Query<(Entity, &T, Option<&T::Handles>), Changed<T>>,
    mut removed: RemovedComponents<T>,
    with_handles: Query<(), (With<T::Handles>, Without<T>)>,
    mut commands: Commands,
) {
    for entity in removed.read() {
        if with_handles.get(entity).is_some() {
            commands.remove::<T::Handles>(entity);
        }
    }
    for (entity, component, known) in changed.iter() {
        match (component.handles(&mut names), known) {
            (Some(handles), Some(known)) if handles == *known => {}
            (Some(handles), _) => commands.insert(entity, handles),
            (None, Some(_)) => commands.remove::<T::Handles>(entity),
            (None, None) => {}
        }
    }
}

/// Adds the table of asset names and the systems that derive the handle components.
///
/// The systems run in the phase `Derive`, so a system in `Collect` or later sees the handle of
/// a name in the frame in which the name was written.
pub struct AssetPlugin;

impl Plugin for AssetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(AssetNames::default());
        // All three write the table of names, so they run in a row.
        app.add_system_in(
            Phase::Derive,
            (
                derive_handles::<Mesh>,
                derive_handles::<Material>,
                derive_handles::<Skybox>,
            )
                .chain(),
        );
    }

    fn name(&self) -> &'static str {
        "AssetPlugin"
    }
}
