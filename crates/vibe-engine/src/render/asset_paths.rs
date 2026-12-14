//! The paths of assets in the copies that the renderer reads.
//!
//! A game writes the path of a model, a texture or a sky picture against the asset root
//! (REQ-ASSET-001). The copies that the renderer gets hold the file instead: the path in its
//! one spelling (REQ-ASSET-002), under the root. The renderer names the asset by it in its
//! messages. It opens no file: the loading system has read it into a store (REQ-ASSET-005).
//!
//! Next to the file, the copies hold the handle of each asset (REQ-ASSET-004). The renderer
//! finds the asset in its store, and what it has made from it, by the handle. It is the
//! handle that the table of names gives for the text, so it is the one in the handle
//! components of REQ-ASSET-003.

use vibe_assets::{AssetId, AssetNames, AssetRoot, GltfScene, HdrImage, Texture};
use vibe_core::ecs::World;
use vibe_renderer::{Material, MeshSource, Skybox, TextLook};
use vibe_text::FontFile;

/// The asset root of a world. A world without one reads paths against the working directory.
pub(super) fn root_of(world: &World) -> AssetRoot {
    world
        .get_resource::<AssetRoot>()
        .cloned()
        .unwrap_or_default()
}

/// The handles of the textures of a material: base colour, metallic and roughness, normal,
/// emissive and occlusion.
pub(crate) type TextureIds = [Option<AssetId>; 5];

/// The handle of the model that a mesh source names.
pub(super) fn model_id(names: &mut AssetNames, source: &MeshSource) -> Option<AssetId> {
    match source {
        MeshSource::Asset(path) => Some(names.handle::<GltfScene>(path).id()),
        MeshSource::Primitive(_) => None,
    }
}

/// The handles of the textures that a material names.
pub(super) fn texture_ids(names: &mut AssetNames, material: &Material) -> TextureIds {
    [
        &material.base_color_texture,
        &material.metallic_roughness_texture,
        &material.normal_texture,
        &material.emissive_texture,
        &material.ao_texture,
    ]
    .map(|path| Some(names.handle::<Texture>(path.as_deref()?).id()))
}

/// The handle of a picture that is named on its own.
pub(super) fn texture_id(names: &mut AssetNames, picture: &str) -> AssetId {
    names.handle::<Texture>(picture).id()
}

/// The handle of the picture that a sky names.
pub(super) fn picture_id(names: &mut AssetNames, sky: &Skybox) -> Option<AssetId> {
    Some(names.handle::<HdrImage>(sky.picture.as_deref()?).id())
}

/// The handle of the font that a text names.
pub(super) fn font_id(names: &mut AssetNames, look: &TextLook) -> Option<AssetId> {
    Some(names.handle::<FontFile>(look.font.as_deref()?).id())
}

/// A copy of a mesh source with the file of its model.
pub(super) fn mesh(root: &AssetRoot, source: &MeshSource) -> MeshSource {
    match source {
        MeshSource::Asset(path) => MeshSource::Asset(root.file_of(path)),
        MeshSource::Primitive(_) => source.clone(),
    }
}

/// A copy of a material with the files of its textures.
pub(super) fn material(root: &AssetRoot, material: &Material) -> Material {
    let mut copy = material.clone();
    for path in [
        &mut copy.base_color_texture,
        &mut copy.metallic_roughness_texture,
        &mut copy.normal_texture,
        &mut copy.emissive_texture,
        &mut copy.ao_texture,
    ] {
        resolve(root, path);
    }
    copy
}

/// A copy of a sky with the file of its picture.
pub(super) fn skybox(root: &AssetRoot, sky: &Skybox) -> Skybox {
    let mut copy = sky.clone();
    resolve(root, &mut copy.picture);
    copy
}

fn resolve(root: &AssetRoot, path: &mut Option<String>) {
    if let Some(path) = path {
        *path = root.file_of(path);
    }
}

#[cfg(test)]
mod tests {
    use vibe_core::Transform;
    use vibe_renderer::Mesh;

    use super::*;
    use crate::render::extraction::extract_scene_data;

    fn world_with_assets() -> World {
        let mut world = World::new();
        world.spawn((Transform::default(), Mesh::asset("./models//hero.glb")));
        world.spawn((
            Transform::default(),
            Mesh::cube(),
            Material {
                base_color_texture: Some("textures/wood.png".to_owned()),
                normal_texture: Some("textures\\wood_n.png".to_owned()),
                ..Default::default()
            },
        ));
        world.spawn(Skybox {
            picture: Some("sky/day.hdr".to_owned()),
            ..Default::default()
        });
        world
    }

    fn model_paths(world: &mut World) -> Vec<String> {
        let scene = extract_scene_data(world, (1, 1));
        let models = scene
            .entities
            .iter()
            .filter_map(|entity| match &*entity.mesh {
                MeshSource::Asset(path) => Some(path.clone()),
                MeshSource::Primitive(_) => None,
            });
        models.collect()
    }

    /// REQ-ASSET-001, criteria 1 and 4: the model, the textures and the sky picture that the
    /// renderer gets are files under the root that the game named.
    #[test]
    fn req_asset_001_the_renderer_gets_files_under_the_root() {
        let mut world = world_with_assets();
        world.insert_resource(AssetRoot::new("/games/chess"));

        let scene = extract_scene_data(&mut world, (1, 1));

        let material = scene
            .entities
            .iter()
            .find_map(|entity| entity.material.clone());
        let material = material.expect("an entity with a material");
        assert_eq!(
            material.base_color_texture.as_deref(),
            Some("/games/chess/textures/wood.png")
        );
        assert_eq!(
            material.normal_texture.as_deref(),
            Some("/games/chess/textures/wood_n.png")
        );
        assert_eq!(material.emissive_texture, None);
        let sky = scene.skybox.expect("a sky");
        assert_eq!(sky.picture.as_deref(), Some("/games/chess/sky/day.hdr"));
        assert_eq!(model_paths(&mut world), ["/games/chess/models/hero.glb"]);
    }

    /// REQ-ASSET-001, criterion 3: a world without a root reads against the working directory.
    #[test]
    fn req_asset_001_a_world_without_a_root_keeps_relative_paths() {
        let mut world = world_with_assets();

        assert_eq!(model_paths(&mut world), ["models/hero.glb"]);
    }

    /// The components of the game keep the text that the game wrote.
    #[test]
    fn req_asset_001_the_component_keeps_its_text() {
        let mut world = world_with_assets();
        world.insert_resource(AssetRoot::new("/games/chess"));

        extract_scene_data(&mut world, (1, 1));

        let mut meshes = world.query::<&Mesh>();
        let written = meshes.iter(&world).any(
            |mesh| matches!(&mesh.source, MeshSource::Asset(path) if path == "./models//hero.glb"),
        );
        assert!(written);
    }

    /// REQ-ASSET-004, criterion 5: the copies that the renderer gets hold the handle that the
    /// table of names gives. Two spellings of a path are one handle.
    #[test]
    fn req_asset_004_the_copies_hold_the_handles_of_the_table() {
        let mut world = world_with_assets();
        world.spawn((Transform::default(), Mesh::asset("models/hero.glb")));
        let scene = extract_scene_data(&mut world, (1, 1));
        let names = world.get_resource::<AssetNames>().expect("the table");

        let hero = names.find::<GltfScene>("models/hero.glb").map(|h| h.id());
        let models: Vec<_> = scene.entities.iter().map(|entity| entity.model).collect();
        assert!(hero.is_some());
        assert_eq!(models.iter().filter(|model| **model == hero).count(), 2);

        let textured = scene
            .entities
            .iter()
            .find(|entity| entity.material.is_some());
        let textures = textured.expect("an entity with a material").textures;
        let wood = names.find::<Texture>("textures/wood.png").map(|h| h.id());
        let wood_normals = names.find::<Texture>("textures/wood_n.png").map(|h| h.id());
        assert_eq!(textures, [wood, None, wood_normals, None, None]);
        assert!(wood.is_some() && wood_normals.is_some());

        let sky = names.find::<HdrImage>("sky/day.hdr").map(|h| h.id());
        assert_eq!(scene.sky_picture, sky);
        assert!(sky.is_some());
    }
}
