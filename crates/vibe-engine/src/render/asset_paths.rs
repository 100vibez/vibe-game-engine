//! The paths of assets in the copies that the renderer reads.
//!
//! A game writes the path of a model, a texture or a sky picture against the asset root
//! (REQ-ASSET-001). The copies that the renderer gets hold the file instead: the path in its
//! one spelling (REQ-ASSET-002), under the root. So the renderer opens the right file, and two
//! spellings of one path are one entry in its maps.

use vibe_assets::AssetRoot;
use vibe_core::ecs::World;
use vibe_renderer::{Material, MeshSource, Skybox};

/// The asset root of a world. A world without one reads paths against the working directory.
pub(super) fn root_of(world: &World) -> AssetRoot {
    world
        .get_resource::<AssetRoot>()
        .cloned()
        .unwrap_or_default()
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
        let scene = extract_scene_data(world, 1.0);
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

        let scene = extract_scene_data(&mut world, 1.0);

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

        extract_scene_data(&mut world, 1.0);

        let mut meshes = world.query::<&Mesh>();
        let written = meshes.iter(&world).any(
            |mesh| matches!(&mesh.source, MeshSource::Asset(path) if path == "./models//hero.glb"),
        );
        assert!(written);
    }
}
