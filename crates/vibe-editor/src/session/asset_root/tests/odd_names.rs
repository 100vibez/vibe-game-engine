//! REQ-EDITOR-299, criteria 1, 5 and 6: names that are rare, each through a save and through the
//! conversion of the project.

use serde_json::json;
use vibe_scene::{ComponentType, ComponentTypes, FieldKind, OverrideData};

use super::*;
use crate::asset_names::{convert_project, KeptName};

/// A scene that a person wrote, which the conversion reads.
const BY_HAND: &str = "Content/by_hand.vscene";

impl Desk {
    /// Adds a picture with a `.vmeta` and gives the name with its identity.
    fn add_picture(&mut self, path: &str) -> String {
        self.add_picture_without_vmeta(path);
        let metadata = VMeta::generate(AssetTypeId::Texture2D);
        let beside = vmeta_path_for(self.root().join(path));
        metadata.save(beside).expect("a .vmeta");
        self.identity(path)
    }

    fn add_picture_without_vmeta(&self, path: &str) {
        let picture = image::RgbaImage::new(3, 3);
        picture.save(self.root().join(path)).expect("a picture");
    }

    /// The names of the assets in the scene as the conversion writes them, and those that it
    /// keeps. The file has the entities of the open scene.
    fn convert(&self) -> (Vec<(String, String)>, Vec<KeptName>) {
        let file = self.root().join(BY_HAND);
        let document = self.session.active_document().expect("a scene");
        document.save(&file).expect("written");
        let converted = convert_project(&self.root()).expect("converted");
        let text = fs::read_to_string(&file).expect("the scene");
        let mut scenes = converted.scenes.into_iter();
        let kept = scenes.find(|scene| scene.path == Path::new(BY_HAND));
        (self.names_in(&text), kept.expect("it changed").kept)
    }

    /// Each name of an asset in the text of a scene, with the entity that has it.
    fn names_in(&self, text: &str) -> Vec<(String, String)> {
        let mut scene: SceneDocument = serde_json::from_str(text).expect("a scene");
        let mut names = Vec::new();
        scene.visit_asset_names(self.session.component_types(), &mut |found| {
            names.push((found.entity.to_owned(), found.name.clone()));
        });
        names
    }

    /// Checks what both ways make of the open scene: `expected` has the name that each entity
    /// gets, and for one that stays a part of the reason.
    fn check(&mut self, expected: &[(&str, &str, Option<&str>)]) {
        let names: Vec<_> = expected
            .iter()
            .map(|(entity, name, _)| ((*entity).to_owned(), (*name).to_owned()))
            .collect();
        let (converted, kept) = self.convert();
        assert_eq!(converted, names, "the conversion");
        self.session.take_notices();
        let saved = self.save();
        assert_eq!(self.names_in(&saved), names, "the save");

        let notices = self.session.take_notices();
        let warnings: Vec<_> = notices
            .iter()
            .filter(|n| n.level == NoticeLevel::Warn)
            .collect();
        let stay = expected
            .iter()
            .filter_map(|(entity, name, reason)| Some((entity, name, (*reason)?)));
        let stay: Vec<_> = stay.collect();
        assert_eq!(
            (kept.len(), warnings.len()),
            (stay.len(), stay.len()),
            "{notices:?}"
        );
        for (entity, name, reason) in stay {
            let is_said = |found: &KeptName| {
                found.entity == *entity && found.name == *name && found.reason.contains(reason)
            };
            assert!(kept.iter().any(is_said), "{entity}: {kept:?}");
            let text = format!("'{name}' of '{entity}' keeps its name: ");
            let warns = |n: &&crate::session::Notice| {
                n.message.contains(&text) && n.message.contains(reason)
            };
            assert!(warnings.iter().any(warns), "{entity}: {warnings:?}");
        }
        assert!(self.session.unsaved_scenes().is_empty(), "it is saved");
    }
}

/// Criteria 5 and 6: an identity in capital letters and a name with `#` get the identity as the
/// editor writes it, and so does a path that goes up and comes back. A path that leaves the project
/// and an absolute one stay.
#[test]
fn req_editor_299_odd_names_are_the_same_through_a_save_and_the_conversion() {
    let mut desk = Desk::new();
    let hash = desk.add_picture("Content/wall#1.png");
    desk.follow_the_disk();
    let hero = desk.identity(HERO);
    let guid = IdentityName::parse(&hero)
        .expect("an identity")
        .expect("a GUID")
        .guid;
    let capitals = format!("asset://guid/{}", guid.to_string().to_uppercase());
    desk.add_picture_without_vmeta("../outside.png");
    let absolute = desk.root().join(HERO).to_string_lossy().replace('\\', "/");
    for (entity, name) in [
        ("Capitals", capitals.as_str()),
        ("Hash", "Content/wall#1.png"),
        ("Outside", "../outside.png"),
        ("Back in", "Content/../Content/hero.png"),
        ("Absolute", &absolute),
    ] {
        desk.add_sprite(entity, name);
    }

    assert!(hash.ends_with("wall%231.png"), "{hash}");
    let outside = Some("outside of the project");
    desk.check(&[
        ("Capitals", &hero, None),
        ("Hash", &hash, None),
        ("Outside", "../outside.png", outside),
        ("Back in", &hero, None),
        ("Absolute", &absolute, outside),
    ]);
    let beside = vmeta_path_for(desk.folder.path().join("outside.png"));
    assert!(
        !beside.exists(),
        "nothing is written outside of the project"
    );
}

/// Criterion 5: a `.vmeta` that cannot be read is left as it is, and its asset keeps its path.
#[test]
fn req_editor_299_a_damaged_vmeta_keeps_the_path_and_its_bytes() {
    let mut desk = Desk::new();
    desk.add_picture("Content/worn.png");
    let beside = vmeta_path_for(desk.root().join("Content/worn.png"));
    fs::write(&beside, "guid: {").expect("written");
    desk.follow_the_disk();
    desk.add_sprite("Worn", "Content/worn.png");
    desk.add_sprite("Hero", HERO);
    let hero = desk.identity(HERO);

    desk.check(&[
        ("Worn", "Content/worn.png", Some("")),
        ("Hero", &hero, None),
    ]);

    assert_eq!(fs::read_to_string(&beside).expect("the .vmeta"), "guid: {");
}

/// Criterion 5: where no `.vmeta` can be made the asset keeps its path, and the scene is saved.
#[cfg(unix)]
#[test]
fn req_editor_299_a_folder_that_cannot_be_written_keeps_the_path() {
    use std::os::unix::fs::PermissionsExt;

    let mut desk = Desk::new();
    let folder = desk.root().join("Content/Locked");
    fs::create_dir(&folder).expect("a folder");
    desk.add_picture_without_vmeta("Content/Locked/key.png");
    let set = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode));
    set(0o555).expect("locked");
    if fs::write(folder.join("probe"), "").is_ok() {
        eprintln!("This user can write into every folder: nothing to test");
        return;
    }
    desk.add_sprite("Key", "Content/Locked/key.png");
    desk.add_sprite("Hero", HERO);
    let hero = desk.identity(HERO);

    desk.check(&[
        ("Key", "Content/Locked/key.png", Some("")),
        ("Hero", &hero, None),
    ]);

    set(0o755).expect("open again");
    assert!(!vmeta_path_for(folder.join("key.png")).exists());
}

/// Criterion 1: the scene of an instance, the fields that it changes, and a field that a game
/// declares. A text that the game does not declare stays.
#[test]
fn req_editor_299_instances_and_fields_of_a_game_are_named_by_identity() {
    let mut desk = Desk::new();
    let shop = ComponentType::new("Shop", json!({ "sign": null, "note": "" }));
    let types = ComponentTypes::new([shop.field("sign", FieldKind::asset(&["png"]))]);
    let file = desk.root().join(vibe_scene::COMPONENT_TYPES_FILE);
    types.write(&file).expect("the types of the game");
    desk.session.set_game_component_types(&types);

    const ROOM: &str = "Content/room.vscene";
    let mut room = SceneDocument::new("Room");
    let poster = room.create_entity("Poster");
    room.save(desk.root().join(ROOM)).expect("a scene");
    let metadata = VMeta::generate(AssetTypeId::Scene);
    let beside = vmeta_path_for(desk.root().join(ROOM));
    metadata.save(beside).expect("a .vmeta");
    desk.follow_the_disk();

    let mut stall = EntityData::new("Stall");
    let data = |value| ComponentData(value);
    let sign = json!({ "sign": HERO, "note": HERO });
    stall.components.insert("Shop".to_owned(), data(sign));
    let mut place = EntityData::new("Place").with_instance(ROOM);
    let mut changes = OverrideData::of(&[poster]);
    let picture = json!({ "picture": HERO });
    changes.set.insert("Sprite".to_owned(), data(picture));
    changes.add.insert(
        "Shop".to_owned(),
        data(json!({ "sign": HERO, "note": HERO })),
    );
    place.instance.as_mut().expect("one").overrides = vec![changes];
    let document = desk.session.active_document_mut().expect("a scene");
    document.entities.extend([stall, place]);
    let (hero, room) = (desk.identity(HERO), desk.identity(ROOM));

    desk.check(&[
        ("Stall", &hero, None),
        ("Place", &room, None),
        ("Place", &hero, None),
        ("Place", &hero, None),
    ]);

    let saved = desk.save();
    let notes = saved.matches(&format!("\"note\": \"{HERO}\"")).count();
    assert_eq!(notes, 2, "{saved}");
}
