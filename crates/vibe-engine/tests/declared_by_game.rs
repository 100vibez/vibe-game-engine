//! REQ-ASSET-024, criterion 9: a build has the assets in the fields that a component type of the
//! game declares as assets.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vibe_engine::assets::project::{Project, ProjectPacks};
use vibe_engine::assets::{
    vmeta_path_for, AssetReader, AssetRoot, AssetTypeId, IdentityName, ProjectDescriptor, VMeta,
};
use vibe_engine::scene::{ComponentData, ComponentType, EntityData, FieldKind, SceneDocument};
use vibe_engine::Game;

/// A component of the game. The build knows of `sign` and `goods.first`, and not of `note`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Shop {
    sign: Option<String>,
    goods: Goods,
    note: String,
}
vibe_engine::component!(Shop);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Goods {
    first: String,
}

/// A folder in the temporary folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("vibe-declared-{}", Uuid::new_v4()));
        fs::create_dir_all(&folder).expect("the folder is made");
        Self(folder)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const SIGN: &str = "Content/sign.png";
const NOTE: &str = "Content/note.png";

fn game_on(folder: &Path) -> Game {
    let project = Project::open(folder).expect("the project opens");
    let shop = ComponentType::of::<Shop>("Shop")
        .field("sign", FieldKind::asset(&["png"]))
        .field("goods.first", FieldKind::asset(&[]));
    Game::new()
        .register_component::<Shop>("Shop")
        .describe_component(shop)
        .project(project)
}

/// A project whose start scene has an entity with `shop`, and that has a few files.
fn project_with(shop: &Shop) -> Folder {
    let folder = Folder::new();
    let root = folder.path();
    fs::create_dir_all(root.join("Content")).expect("a folder");
    for file in [SIGN, NOTE, "Content/wood.png", "outside.vscene"] {
        fs::write(root.join(file), file).expect("a file");
    }
    let sheet = "picture = \"Content/wood.png\"\n[grid]\ncell = [8, 8]\ncolumns = 1\nrows = 1\n";
    fs::write(root.join("Content/coins.vsheet"), sheet).expect("a sheet");
    write_scene(&root.join("Content/Other.vscene"), Vec::new());
    let data = ComponentData::from_value(shop).expect("the component");
    let shop = EntityData::new("The shop").with_component("Shop", data);
    write_scene(&root.join("Content/Start.vscene"), vec![shop]);
    let mut project = ProjectDescriptor::new("Game");
    project.startup.default_scene = Some("Start.vscene".to_owned());
    let file = root.join("Game.vproject");
    project.save(&file).expect("the project file");
    folder
}

fn write_scene(file: &Path, entities: Vec<EntityData>) {
    let mut scene = SceneDocument::new("Scene");
    scene.entities = entities;
    scene.save(file).expect("the scene is written");
}

/// Builds the packs, and gives the names of the assets in them, or the error.
fn packed(folder: &Folder) -> Result<Vec<String>, String> {
    let report = game_on(folder.path()).build_packs(&folder.path().join("Build"));
    let report = report.map_err(|error| error.to_string())?;
    Ok(report.assets.names)
}

/// What is chosen in the Inspector is in the build, by path and by identity. A text in a field
/// that is not declared is not.
#[test]
fn req_asset_024_a_build_has_the_assets_of_a_declared_field_of_the_game() {
    let folder = project_with(&Shop {
        sign: Some(SIGN.to_owned()),
        note: NOTE.to_owned(),
        ..Shop::default()
    });
    assert_eq!(packed(&folder), Ok(vec![SIGN.to_owned()]));

    let metadata = VMeta::generate(AssetTypeId::Texture2D);
    let name = IdentityName::new(metadata.guid).to_string();
    let folder = project_with(&Shop {
        sign: Some(name.clone()),
        ..Shop::default()
    });
    let beside = vmeta_path_for(folder.path().join(SIGN));
    metadata.save(beside).expect("the .vmeta");
    assert!(packed(&folder).expect("built").contains(&SIGN.to_owned()));

    // The finished game finds it by the identity, without the files of the project.
    let packs = ProjectPacks::in_folder(&folder.path().join("Build"));
    let root = AssetRoot::new("nowhere");
    let reader = AssetReader::of_pack_files(&packs.assets, &packs.asset_index, &root);
    let reader = reader.expect("the pack");
    let table = vibe_engine::assets::AssetIdentities::of_pack(&root, &reader).expect("the table");
    let root = root.with_identities(table);
    let file = root.path_of(&name).expect("the asset");
    let bytes = reader.read(root.file_of(file.as_str()));
    assert_eq!(bytes.expect("the file"), SIGN.as_bytes());
}

/// A sheet comes with its picture. A scene of the project is in the pack of scenes.
#[test]
fn req_asset_024_a_declared_field_brings_what_its_asset_shows() {
    let with = |first: &str| {
        project_with(&Shop {
            goods: Goods {
                first: first.to_owned(),
            },
            ..Shop::default()
        })
    };
    let sheet = packed(&with("Content/coins.vsheet"));
    let expected = ["Content/coins.vsheet", "Content/wood.png"].map(str::to_owned);
    assert_eq!(sheet, Ok(expected.to_vec()));
    assert_eq!(packed(&with("Content/Other.vscene")), Ok(Vec::new()));

    let metadata = VMeta::generate(AssetTypeId::Scene);
    let folder = with(&IdentityName::new(metadata.guid).to_string());
    let beside = vmeta_path_for(folder.path().join("Content/Other.vscene"));
    metadata.save(beside).expect("the .vmeta");
    assert_eq!(packed(&folder), Ok(Vec::new()), "the scene by its identity");
}

/// What cannot be in the build fails it, with the scene and the entity.
#[test]
fn req_asset_024_a_declared_field_without_its_file_fails_the_build() {
    for (sign, why) in [
        ("Content/gone.png", "Content/gone.png"),
        ("Content/gone.glb", "Content/gone.glb"),
        ("outside.vscene", "not a scene of the content folders"),
        (
            "asset://guid/11111111-2222-4333-8444-555555555555",
            "no asset has the GUID",
        ),
    ] {
        let folder = project_with(&Shop {
            sign: Some(sign.to_owned()),
            ..Shop::default()
        });
        let error = packed(&folder).expect_err(sign);
        for part in [why, "'The shop'", "Content/Start.vscene"] {
            assert!(error.contains(part), "{sign}: {error}");
        }
    }
}
