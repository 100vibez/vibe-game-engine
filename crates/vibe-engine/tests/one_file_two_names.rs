//! Scenes that name one file in two ways, by a path against the folder of the project and by
//! its absolute path, in a build (REQ-ASSET-012 and REQ-ASSET-013, issue #1370).

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;
use vibe_engine::assets::project::{Project, ProjectPacks};
use vibe_engine::assets::{guid_of_name, AssetReader, AssetRoot, IndexReader, ProjectDescriptor};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};

/// A folder in the temporary folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!("vibe-one-file-two-names-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the folder is made");
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(file: &Path, bytes: &[u8]) {
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    fs::write(file, bytes).expect("the file is written");
}

/// A project in `root` whose start scene has an entity for each of the pictures.
fn make_project(root: &Path, pictures: &[&str]) {
    let mut scene = SceneDocument::new("Start");
    for picture in pictures {
        let material = Material {
            base_color_texture: Some((*picture).to_owned()),
            ..Material::default()
        };
        let material = ComponentData::from_value(&material).expect("the component is written");
        let entity = EntityData::with_id(Uuid::new_v4(), *picture);
        scene
            .entities
            .push(entity.with_component("Material", material));
    }
    let file = root.join("Content/Scenes/Start.vscene");
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    scene.save(&file).expect("the scene is written");
    let mut project = ProjectDescriptor::new("Game");
    project.startup.default_scene = Some("Scenes/Start.vscene".to_owned());
    project
        .save(&root.join("Game.vproject"))
        .expect("the project file is written");
}

fn open(folder: &Path) -> Game {
    Game::new().project(Project::open(folder).expect("the project opens"))
}

/// Each file is in the pack once, and the game of the build finds it by the text of each
/// scene, with the files of the project gone. The build is in a folder above the pictures, so
/// their absolute paths lie under its root.
#[test]
fn req_asset_012_a_file_that_scenes_name_in_two_ways_is_packed_once_and_found() {
    let folder = Folder::new();
    let root = folder.0.join("Game");
    let (inside, outside) = (
        root.join("Content/in.png"),
        folder.0.join("Elsewhere/out.png"),
    );
    write(&inside, b"the picture inside");
    write(&outside, b"the picture outside");
    let absolute = |file: &Path| file.to_str().expect("the path is text").to_owned();
    let (inside, outside) = (absolute(&inside), absolute(&outside));
    let names = [
        "Content/in.png",
        inside.as_str(),
        "../Elsewhere/out.png",
        outside.as_str(),
    ];
    make_project(&root, &names);

    // The build is made, and then lies in the folder above both pictures.
    let out = folder.0.as_path();
    open(&root).build_packs(out).expect("the packs are built");
    fs::copy(root.join("Game.vproject"), out.join("Game.vproject")).expect("copied");
    fs::remove_dir_all(&root).expect("the project is removed");
    fs::remove_dir_all(folder.0.join("Elsewhere")).expect("the picture is removed");

    let index = fs::read(ProjectPacks::in_folder(out).asset_index).expect("the index");
    let index = IndexReader::load(index.as_slice()).expect("the index is read");
    let place = |name: &str| index.get(&guid_of_name(name)).expect("an entry").offset;
    assert_eq!(place(names[0]), place(names[1]));
    assert_eq!(place(names[2]), place(names[3]));
    assert_ne!(place(names[0]), place(names[2]));

    let mut app = open(out).into_app();
    app.update();
    let world = app.world_mut();
    let asset_root = world.get_resource::<AssetRoot>().expect("a root").clone();
    let reader = world.get_resource::<AssetReader>().expect("a reader");
    for (at, name) in names.iter().enumerate() {
        let read = reader.read(asset_root.file_of(name)).expect(name);
        let expected: &[u8] = if at < 2 {
            b"the picture inside"
        } else {
            b"the picture outside"
        };
        assert_eq!(read, expected, "{name}");
    }
}
