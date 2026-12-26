//! REQ-EDITOR-299, criterion 4: the sun of a sky picture is found by path, by identity and
//! after the picture moved.

use std::fs;
use std::path::Path;

use glam::Vec3;
use serde_json::Value;
use tempfile::TempDir;
use vibe_assets::{vmeta_path_for, AssetTypeId, IdentityName, VMeta};

use crate::picture_sun::{click, environment, pair, picture, SET};
use crate::support;

/// The direction of the light after "Set Sun from Sky", with the picture named by `name`.
fn sun_of(dir: &TempDir, root: &Path, name: &str) -> Value {
    let mut session = support::session(dir);
    session.open_project(root).expect("the project opens");
    session.new_scene();
    let scene = session.active_document_mut().expect("a scene");
    pair(scene, Path::new(name), 0.0, Vec3::NEG_Y);
    let mut harness = environment(session);
    click(&mut harness, SET);
    let scene = harness.state().session.active_document();
    let sun = scene.expect("a scene").find_entity_by_name("Sun");
    sun.expect("the sun").components["DirectionalLight"].0["direction"].clone()
}

#[test]
fn req_editor_299_the_sun_of_a_sky_picture_is_found_by_its_identity() {
    const SKY: &str = "Content/sky.hdr";
    let dir = TempDir::new().expect("temp dir");
    let root = support::project(&dir, "sun", "Sun");
    picture(&root.join(SKY), &[(36.0, 24.0)]);
    let metadata = VMeta::generate(AssetTypeId::Texture2D);
    metadata
        .save(vmeta_path_for(root.join(SKY)))
        .expect("a .vmeta");
    let name = IdentityName::new(metadata.guid).with_hint(SKY).to_string();

    let by_path = sun_of(&dir, &root, SKY);
    assert_eq!(sun_of(&dir, &root, &name), by_path);
    for end in ["", ".vmeta"] {
        let file = |name: &str| root.join(format!("Content/{name}{end}"));
        fs::rename(file("sky.hdr"), file("dawn.hdr")).expect("moved");
    }
    assert_eq!(sun_of(&dir, &root, &name), by_path, "at its new place");
}
