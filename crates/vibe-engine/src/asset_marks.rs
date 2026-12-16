//! The marks on entities whose assets are not all loaded (REQ-ASSET-007).

use vibe_assets::{Assets, EncodedImage, GltfScene, Handle, HdrImage, LoadState, Sheet, TileGrid};
use vibe_audio::{Sound, SoundDescription, StreamedSound, SurfaceSounds};
use vibe_core::ecs::{Commands, Entity, Query, Res, ResMut, With};
use vibe_text::FontFile;

use crate::asset_handles::{
    AudioSourceAssets, MaterialAssets, MenuAssets, MeshAssets, SkyboxAssets, SpriteAnimationAssets,
    SpriteAssets, SurfaceAssets, TextInWorldAssets, TextOnScreenAssets, TileLayerAssets,
};
use crate::asset_loading::{AssetHandles, AssetWork, Named};

/// Marks an entity that names at least one asset that is not loaded yet.
///
/// The engine adds and removes it. A game reads it, most often as a filter: a world is ready
/// to be shown when no entity has this mark.
///
/// An asset that failed does not count: see [`FailedAssets`]. A model is loaded when the
/// pictures that its file names are loaded or failed, so an entity waits for them with its
/// model. It is the same with a sheet and its picture, also that of a tile layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitingForAssets;
vibe_core::component!(WaitingForAssets);

/// Marks an entity that names at least one asset that failed.
///
/// The engine adds and removes it. The state of the asset in its store holds the reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FailedAssets;
vibe_core::component!(FailedAssets);

/// The handle components of an entity.
type Handles<'a> = (
    Option<&'a MeshAssets>,
    Option<&'a MaterialAssets>,
    Option<&'a SpriteAssets>,
    Option<&'a SpriteAnimationAssets>,
    Option<&'a TileLayerAssets>,
    Option<&'a SkyboxAssets>,
    Option<&'a TextOnScreenAssets>,
    Option<&'a TextInWorldAssets>,
    Option<&'a MenuAssets>,
    Option<&'a AudioSourceAssets>,
    Option<&'a SurfaceAssets>,
);

/// The handle components and the marks of an entity.
type Marked<'a> = (
    Entity,
    Handles<'a>,
    Option<&'a WaitingForAssets>,
    Option<&'a FailedAssets>,
);

/// The stores that the states are read from.
type Stores<'w> = (
    Res<'w, Assets<GltfScene>>,
    Res<'w, Assets<EncodedImage>>,
    Res<'w, Assets<HdrImage>>,
    Res<'w, Assets<FontFile>>,
    Res<'w, Assets<Sound>>,
    Res<'w, Assets<StreamedSound>>,
    (
        Res<'w, Assets<Sheet>>,
        Res<'w, Assets<TileGrid>>,
        Res<'w, Assets<SurfaceSounds>>,
        Res<'w, Assets<SoundDescription>>,
    ),
);

/// Keeps the marks of the entities in step with the states of their assets.
///
/// It looks at the entities whose handle components changed in this frame. When an asset
/// changed its state, it also looks at the entities that wait. When an asset that was
/// loaded failed (REQ-ASSET-008), it looks at every entity. It writes only where a mark
/// differs.
pub(crate) fn mark_entities(
    mut work: ResMut<AssetWork>,
    waiting: Query<Entity, With<WaitingForAssets>>,
    entities: Query<Marked<'_>>,
    stores: Stores<'_>,
    mut commands: Commands,
) {
    if work.entities.is_empty() && !work.states_changed {
        return;
    }
    let mut look_at = std::mem::take(&mut work.entities);
    if std::mem::take(&mut work.states_changed) {
        look_at.extend(waiting.iter());
    }
    if std::mem::take(&mut work.loaded_failed) {
        look_at.extend(entities.iter().filter_map(with_handles));
    }
    look_at.sort_unstable();
    look_at.dedup();
    for entity in look_at {
        let Some(marked) = entities.get(entity) else {
            continue;
        };
        let (_, handles, is_waiting, is_failed) = marked;
        let (mut waits, mut failed) = (false, false);
        each_named(handles, &mut |named| match state_of(&stores, named) {
            LoadState::Loaded => {}
            LoadState::Failed(_) => failed = true,
            LoadState::NotLoaded | LoadState::Loading => waits = true,
        });
        match (waits, is_waiting.is_some()) {
            (true, false) => commands.insert(entity, WaitingForAssets),
            (false, true) => commands.remove::<WaitingForAssets>(entity),
            _ => {}
        }
        match (failed, is_failed.is_some()) {
            (true, false) => commands.insert(entity, FailedAssets),
            (false, true) => commands.remove::<FailedAssets>(entity),
            _ => {}
        }
    }
}

/// Calls `each` with every asset that the handle components of an entity name.
fn each_named(handles: Handles<'_>, each: &mut dyn FnMut(Named)) {
    let (mesh, material, sprite, animation, tiles, sky, text, world_text, menu, sound, surface) =
        handles;
    mesh.inspect(|handles| handles.named(each));
    material.inspect(|handles| handles.named(each));
    sprite.inspect(|handles| handles.named(each));
    animation.inspect(|handles| handles.named(each));
    tiles.inspect(|handles| handles.named(each));
    sky.inspect(|handles| handles.named(each));
    text.inspect(|handles| handles.named(each));
    world_text.inspect(|handles| handles.named(each));
    menu.inspect(|handles| handles.named(each));
    sound.inspect(|handles| handles.named(each));
    surface.inspect(|handles| handles.named(each));
}

/// The entity, if it names an asset.
fn with_handles((entity, handles, ..): Marked<'_>) -> Option<Entity> {
    let mut names_any = false;
    each_named(handles, &mut |_| names_any = true);
    names_any.then_some(entity)
}

fn state_of(
    (models, images, skies, fonts, sounds, streams, (sheets, tiles, surfaces, descriptions)): &Stores<'_>,
    named: Named,
) -> LoadState {
    match named {
        Named::Model(id) => models.load_state(&Handle::new(id)),
        Named::Image(id) => images.load_state(&Handle::new(id)),
        Named::Sky(id) => skies.load_state(&Handle::new(id)),
        Named::Font(id) => fonts.load_state(&Handle::new(id)),
        Named::Sound(id) => sounds.load_state(&Handle::new(id)),
        Named::Stream(id) => streams.load_state(&Handle::new(id)),
        Named::Sheet(id) => sheets.load_state(&Handle::new(id)),
        Named::Tiles(id) => tiles.load_state(&Handle::new(id)),
        Named::Surface(id) => surfaces.load_state(&Handle::new(id)),
        Named::Computed(id) => descriptions.load_state(&Handle::new(id)),
    }
}
