//! A build of a project warns of the assets that a scene names by an absolute path
//! (REQ-ASSET-024, criterion 8).

use std::fs;
use std::path::{Path, PathBuf};

use uuid::Uuid;
use vibe_engine::assets::project::Project;
use vibe_engine::assets::ProjectDescriptor;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};
use vibe_engine::Game;

const STONE: &str = "Content/Textures/stone.png";
const WOOD: &str = "Content/Textures/wood.png";

/// A project in the temporary folder that no other test uses, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("vibe-absolute-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        for inner in ["Content/Scenes", "Content/Textures"] {
            fs::create_dir_all(folder.join(inner)).expect("the folder is made");
        }
        for picture in [STONE, WOOD] {
            fs::write(folder.join(picture), b"not a real picture").expect("written");
        }
        let mut project = ProjectDescriptor::new("Game");
        project.startup.default_scene = Some("Scenes/Start.vscene".to_owned());
        let saved = project.save(&folder.join("Game.vproject"));
        saved.expect("the project file is written");
        Self(folder)
    }

    /// Writes a scene whose entities each show the picture beside their name.
    fn scene(&self, name: &str, entities: &[(&str, &str)]) {
        let mut scene = SceneDocument::new(name);
        for (entity, picture) in entities {
            let sprite = Sprite {
                picture: Some((*picture).to_owned()),
                ..Sprite::default()
            };
            let sprite = ComponentData::from_value(&sprite).expect("a component");
            let entity = EntityData::with_id(Uuid::new_v4(), *entity);
            scene.entities.push(entity.with_component("Sprite", sprite));
        }
        let file = self.0.join(format!("Content/Scenes/{name}.vscene"));
        scene.save(&file).expect("the scene is written");
    }

    /// A path of the project as this computer names it.
    fn absolute(&self, name: &str) -> String {
        let file: &Path = &self.0.join(name);
        file.to_string_lossy().replace('\\', "/")
    }

    fn warnings(&self) -> Vec<String> {
        let project = Project::open(&self.0).expect("the project opens");
        let game = Game::new().project(project);
        let report = game.build_packs(&self.0.join("Build"));
        report.expect("the packs are built").asset_warnings
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One warning for each name and scene, with the first entity that has it.
#[test]
fn req_asset_024_a_build_warns_of_each_absolute_name_of_a_scene() {
    let folder = Folder::new("warns");
    let (stone, wood) = (folder.absolute(STONE), folder.absolute(WOOD));
    folder.scene(
        "Start",
        &[("Wall", &stone), ("Gate", &stone), ("Door", &wood)],
    );
    folder.scene("Two", &[("Tower", &stone), ("Path", STONE)]);

    let warnings = folder.warnings();

    let expected = [
        ("Start", "Wall", &stone),
        ("Start", "Door", &wood),
        ("Two", "Tower", &stone),
    ];
    assert_eq!(warnings.len(), expected.len(), "{warnings:?}");
    for (warning, (scene, entity, name)) in warnings.iter().zip(expected) {
        for part in [
            &format!("'Content/Scenes/{scene}.vscene'"),
            &format!("'{entity}'"),
            &format!("'{name}'"),
        ] {
            assert!(warning.contains(part.as_str()), "{part}: {warning}");
        }
    }
}

#[test]
fn req_asset_024_a_build_does_not_warn_of_names_against_the_project() {
    let folder = Folder::new("quiet");
    folder.scene("Start", &[("Wall", STONE), ("Door", WOOD)]);

    assert_eq!(folder.warnings(), Vec::<String>::new());
}

/// A name that begins with a drive of Windows is a warning on every system. A folder can have
/// the name `C:` where the system is not Windows, so the build finds the file there.
#[cfg(not(windows))]
#[test]
fn req_asset_024_a_build_warns_of_a_name_that_begins_with_a_drive() {
    let folder = Folder::new("drive");
    let logo = "C:/art/logo.png";
    let file = folder.0.join(logo);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    fs::write(file, b"not a real picture").expect("written");
    folder.scene("Start", &[("Sign", logo)]);

    let warnings = folder.warnings();

    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("'C:/art/logo.png'"), "{warnings:?}");
}
