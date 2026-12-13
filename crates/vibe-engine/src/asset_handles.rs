//! The handles of the assets that an entity names (REQ-ASSET-003).
//!
//! A game writes the path of a model, a texture, a sky picture, a font or a sound as text, in
//! `Mesh`, `Material`, `Skybox`, `TextOnScreen`, `TextInWorld`, `Menu` and `AudioSource`. For
//! each of them the engine keeps a second component on the same entity, with the handles of the
//! assets that the text names. A game reads it and never writes it. The pattern is that of
//! `Transform` and `GlobalTransform`.

use vibe_assets::{AssetNames, Assets, EncodedImage, GltfScene, Handle, HdrImage};
use vibe_audio::{AudioSource, AudioSystems, Sound, StreamedSound};
use vibe_core::ecs::SystemOrder;
use vibe_core::ecs::{
    Changed, Commands, Component, Entity, Query, RemovedComponents, ResMut, With, Without,
};
use vibe_core::{App, Phase, Plugin};
use vibe_physics::Collider;
use vibe_renderer::{Material, Mesh, MeshSource, Skybox, TextInWorld, TextOnScreen};
use vibe_text::FontFile;

use crate::ui::Menu;

use crate::asset_holds::{count_holds, AssetHolds};
use crate::asset_loading::{
    load_assets, note_changed, AssetFailed, AssetHandles, AssetLoaded, AssetWork, ModelImages,
    Named,
};
use crate::asset_marks::mark_entities;
use crate::asset_queue::AssetQueue;
use crate::asset_uses::{remove_unused, AssetUses};
use crate::model_colliders::{make_model_colliders, note_model_colliders, ModelColliders};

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

/// The handle of the model file that the `Collider` of an entity names (REQ-PHYS-025).
///
/// An entity has it while its collider is made from a model file of its own. A collider made
/// from the model that the `Mesh` of the entity draws has none: [`MeshAssets`] has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColliderAssets {
    model: Handle<GltfScene>,
}
vibe_core::component!(ColliderAssets);

impl ColliderAssets {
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
    base_color: Option<Handle<EncodedImage>>,
    metallic_roughness: Option<Handle<EncodedImage>>,
    normal: Option<Handle<EncodedImage>>,
    emissive: Option<Handle<EncodedImage>>,
    ao: Option<Handle<EncodedImage>>,
}
vibe_core::component!(MaterialAssets);

impl MaterialAssets {
    /// The texture of `Material::base_color_texture`.
    #[must_use]
    pub fn base_color(&self) -> Option<Handle<EncodedImage>> {
        self.base_color
    }

    /// The texture of `Material::metallic_roughness_texture`.
    #[must_use]
    pub fn metallic_roughness(&self) -> Option<Handle<EncodedImage>> {
        self.metallic_roughness
    }

    /// The texture of `Material::normal_texture`.
    #[must_use]
    pub fn normal(&self) -> Option<Handle<EncodedImage>> {
        self.normal
    }

    /// The texture of `Material::emissive_texture`.
    #[must_use]
    pub fn emissive(&self) -> Option<Handle<EncodedImage>> {
        self.emissive
    }

    /// The texture of `Material::ao_texture`.
    #[must_use]
    pub fn ao(&self) -> Option<Handle<EncodedImage>> {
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

/// The handle of the font that the `TextOnScreen` of an entity names.
///
/// A text in the font that comes with the engine has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextOnScreenAssets {
    font: Handle<FontFile>,
}
vibe_core::component!(TextOnScreenAssets);

impl TextOnScreenAssets {
    /// The font.
    #[must_use]
    pub fn font(&self) -> Handle<FontFile> {
        self.font
    }
}

/// The handle of the font that the `TextInWorld` of an entity names.
///
/// A text in the font that comes with the engine has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextInWorldAssets {
    font: Handle<FontFile>,
}
vibe_core::component!(TextInWorldAssets);

impl TextInWorldAssets {
    /// The font.
    #[must_use]
    pub fn font(&self) -> Handle<FontFile> {
        self.font
    }
}

/// The handle of the font that the `Menu` of an entity names.
///
/// A menu in the font that comes with the engine has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuAssets {
    font: Handle<FontFile>,
}
vibe_core::component!(MenuAssets);

impl MenuAssets {
    /// The font.
    #[must_use]
    pub fn font(&self) -> Handle<FontFile> {
        self.font
    }
}

/// The handle of the sound that the `AudioSource` of an entity names (REQ-AUDIO-006).
///
/// A source that is not streamed names a [`Sound`], which is decoded whole on a loading
/// thread. A source that is streamed names a [`StreamedSound`], the bytes of its file, which
/// it decodes while it plays. One file that sources name both ways is two assets. A source
/// without a file has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSourceAssets {
    sound: SoundHandle,
}
vibe_core::component!(AudioSourceAssets);

/// The handle of a sound, of one of its two kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SoundHandle {
    Decoded(Handle<Sound>),
    Streamed(Handle<StreamedSound>),
}

impl AudioSourceAssets {
    /// The sound, for a source that is not streamed.
    #[must_use]
    pub fn sound(&self) -> Option<Handle<Sound>> {
        match self.sound {
            SoundHandle::Decoded(sound) => Some(sound),
            SoundHandle::Streamed(_) => None,
        }
    }

    /// The file of the sound, for a source that is streamed.
    #[must_use]
    pub fn stream(&self) -> Option<Handle<StreamedSound>> {
        match self.sound {
            SoundHandle::Decoded(_) => None,
            SoundHandle::Streamed(stream) => Some(stream),
        }
    }
}

impl AssetHandles for AudioSourceAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(match self.sound {
            SoundHandle::Decoded(sound) => Named::Sound(sound.id()),
            SoundHandle::Streamed(stream) => Named::Stream(stream.id()),
        });
    }
}

impl AssetHandles for MeshAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Model(self.model.id()));
    }
}

impl AssetHandles for ColliderAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Model(self.model.id()));
    }
}

impl AssetHandles for MaterialAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        let textures = [
            self.base_color,
            self.metallic_roughness,
            self.normal,
            self.emissive,
            self.ao,
        ];
        for texture in textures.into_iter().flatten() {
            each(Named::Image(texture.id()));
        }
    }
}

impl AssetHandles for SkyboxAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Sky(self.picture.id()));
    }
}

impl AssetHandles for TextOnScreenAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Font(self.font.id()));
    }
}

impl AssetHandles for TextInWorldAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Font(self.font.id()));
    }
}

impl AssetHandles for MenuAssets {
    fn named(&self, each: &mut dyn FnMut(Named)) {
        each(Named::Font(self.font.id()));
    }
}

impl NamesAssets for AudioSource {
    type Handles = AudioSourceAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<AudioSourceAssets> {
        if self.sound.trim().is_empty() {
            return None;
        }
        let sound = if self.streamed {
            SoundHandle::Streamed(names.handle(&self.sound))
        } else {
            SoundHandle::Decoded(names.handle(&self.sound))
        };
        Some(AudioSourceAssets { sound })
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

impl NamesAssets for Collider {
    type Handles = ColliderAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<ColliderAssets> {
        let (shape, _) = self.shape.model_shape()?;
        let model = names.handle(shape.model.as_deref()?);
        Some(ColliderAssets { model })
    }
}

/// The pictures that a material names, in the order of the fields of [`MaterialAssets`].
pub(crate) fn pictures_of(material: &Material) -> [Option<&str>; 5] {
    [
        material.base_color_texture.as_deref(),
        material.metallic_roughness_texture.as_deref(),
        material.normal_texture.as_deref(),
        material.emissive_texture.as_deref(),
        material.ao_texture.as_deref(),
    ]
}

impl NamesAssets for Material {
    type Handles = MaterialAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<MaterialAssets> {
        let pictures = pictures_of(self).map(|path| path.map(|path| names.handle(path)));
        let [base_color, metallic_roughness, normal, emissive, ao] = pictures;
        let handles = MaterialAssets {
            base_color,
            metallic_roughness,
            normal,
            emissive,
            ao,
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

impl NamesAssets for TextOnScreen {
    type Handles = TextOnScreenAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<TextOnScreenAssets> {
        let font = names.handle(self.look.font.as_deref()?);
        Some(TextOnScreenAssets { font })
    }
}

impl NamesAssets for Menu {
    type Handles = MenuAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<MenuAssets> {
        let font = names.handle(self.look.text.font.as_deref()?);
        Some(MenuAssets { font })
    }
}

impl NamesAssets for TextInWorld {
    type Handles = TextInWorldAssets;

    fn handles(&self, names: &mut AssetNames) -> Option<TextInWorldAssets> {
        let font = names.handle(self.look.font.as_deref()?);
        Some(TextInWorldAssets { font })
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

/// Adds what the assets of a game need: the table of names, the stores, the events, and the
/// systems that derive the handle components, count the uses of the assets, load them, mark
/// the entities and remove the assets that nothing uses.
///
/// The stores are the resources `Assets<GltfScene>` for models, `Assets<EncodedImage>` for the
/// pictures of materials, `Assets<HdrImage>` for sky pictures, `Assets<FontFile>` for fonts,
/// and `Assets<Sound>` and `Assets<StreamedSound>` for sounds. Each answers for a handle with
/// the state of the asset, and with its data when it is loaded.
///
/// The systems run in the phase `Derive`, in this order: handles, uses, loading, events,
/// colliders made from models, marks, removal. So a system in `Collect` or later sees, in the
/// frame in which a name was written, the handle of the name, the state of its asset and the
/// marks of the entity. They run before the systems of sound (`AudioSystems`), so that a
/// source plays in the frame in which its sound becomes loaded.
///
/// An asset that nothing has used for the wait of `AssetRemovalWait` is removed. The
/// resource `AssetHolds` keeps an asset loaded without an entity.
pub struct AssetPlugin;

impl Plugin for AssetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(AssetNames::default());
        app.insert_resource(Assets::<GltfScene>::default());
        app.insert_resource(Assets::<EncodedImage>::default());
        app.insert_resource(Assets::<HdrImage>::default());
        app.insert_resource(Assets::<FontFile>::default());
        app.insert_resource(Assets::<Sound>::default());
        app.insert_resource(Assets::<StreamedSound>::default());
        app.insert_resource(ModelImages::default());
        app.insert_resource(AssetWork::default());
        app.insert_resource(AssetQueue::default());
        app.insert_resource(AssetUses::default());
        app.insert_resource(AssetHolds::default());
        app.insert_resource(ModelColliders::default());
        app.add_event::<AssetLoaded>();
        app.add_event::<AssetFailed>();
        // They write the table of names, the stores and the notes of the frame, so they run
        // in a row. The handles and the notes are grouped, because a chain takes at most 20
        // systems.
        app.add_system_in(
            Phase::Derive,
            (
                (
                    derive_handles::<Mesh>,
                    derive_handles::<Material>,
                    derive_handles::<Skybox>,
                    derive_handles::<TextOnScreen>,
                    derive_handles::<TextInWorld>,
                    derive_handles::<Menu>,
                    derive_handles::<Collider>,
                    derive_handles::<AudioSource>,
                )
                    .chain(),
                (
                    note_changed::<MeshAssets>,
                    note_changed::<MaterialAssets>,
                    note_changed::<SkyboxAssets>,
                    note_changed::<TextOnScreenAssets>,
                    note_changed::<TextInWorldAssets>,
                    note_changed::<MenuAssets>,
                    note_changed::<ColliderAssets>,
                    note_changed::<AudioSourceAssets>,
                )
                    .chain(),
                count_holds,
                load_assets,
                note_model_colliders,
                make_model_colliders,
                mark_entities,
                remove_unused,
            )
                .chain()
                .before(AudioSystems),
        );
    }

    fn name(&self) -> &'static str {
        "AssetPlugin"
    }
}
