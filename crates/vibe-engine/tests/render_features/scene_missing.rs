//! What a scene has and its picture does not show (REQ-RND-037).

use vibe_engine::assets::AssetRoot;
use vibe_engine::renderer::{Material, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::{matte, require_gpu};
use crate::models;
use crate::scene_renderer::{eye, lens, named, Caller};

fn caller() -> Option<Caller> {
    let root = AssetRoot::new(env!("CARGO_TARGET_TMPDIR"));
    let mut caller = Caller::with_root(RenderConfig::default(), root)?;
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    Some(caller)
}

/// The names of the files that could not be read.
fn failed(caller: &Caller) -> Vec<String> {
    let failures = caller.renderer.failures();
    assert!(failures.iter().all(|failed| !failed.reason.is_empty()));
    let names = failures.into_iter().filter_map(|failed| failed.name);
    names.map(|name| name.as_str().to_owned()).collect()
}

#[test]
fn req_rnd_037_the_files_that_cannot_be_read_are_named() {
    let mut caller = require_gpu!(caller());
    let mut scene = SceneDocument::new("Missing files");
    let cube = scene.spawn_cube().position(0.0, 1.0, 0.0);
    cube.material(matte(0.8, 0.3, 0.3)).build();
    caller.show(&scene);
    let whole = caller.draw(1);
    assert!(failed(&caller).is_empty());

    // The entity without its model adds nothing, and the rest is drawn.
    scene
        .spawn("Robot")
        .mesh_asset("models/missing.glb")
        .build();
    caller.show(&scene);
    assert!(caller.draw(1) == whole, "the rest of the scene changed");
    assert_eq!(failed(&caller), ["models/missing.glb"]);

    let material = Material {
        base_color_texture: Some("missing.png".to_owned()),
        ..matte(0.8, 0.3, 0.3)
    };
    scene.spawn_cube().material(material).build();
    caller.show(&scene);
    caller.draw(1);
    assert_eq!(failed(&caller), ["missing.png", "models/missing.glb"]);
    // Nothing is read again, and the answer stays.
    caller.draw(1);
    assert_eq!(failed(&caller), ["missing.png", "models/missing.glb"]);
    assert!(caller.renderer.left_out().is_empty());

    // A scene that names one of them again, and one that names none.
    scene.entities.truncate(2);
    caller.show(&scene);
    caller.draw(1);
    assert_eq!(failed(&caller), ["models/missing.glb"]);
    scene.entities.truncate(1);
    caller.show(&scene);
    caller.draw(1);
    assert!(failed(&caller).is_empty());
}

#[test]
fn req_rnd_037_entities_without_room_are_left_out_and_named() {
    let mut caller = require_gpu!(caller());
    let mut scene = SceneDocument::new("Crowd");
    for x in -2..=2_i16 {
        let cube = scene.spawn(format!("Cube {x}")).mesh_cube();
        let place = cube.position(f32::from(x) * 1.2, 1.0, 0.0);
        place.material(matte(0.5, 0.5, 0.8)).build();
    }
    caller.show(&scene);
    let whole = caller.draw(1);
    assert!(caller.renderer.left_out().is_empty());

    caller.renderer.set_room(Some(3));
    let part = caller.draw(1);
    let left_out = caller.renderer.left_out();
    assert_eq!(left_out.len(), 2);
    // The picture is that of the scene without them.
    let mut rest = scene.clone();
    rest.entities
        .retain(|entity| !left_out.contains(&entity.id));
    caller.show(&rest);
    assert!(caller.draw(1) == part, "the others are not drawn");
    assert!(caller.renderer.left_out().is_empty());

    caller.renderer.set_room(None);
    caller.show(&scene);
    assert!(caller.draw(1) == whole, "with room again");
    assert!(caller.renderer.left_out().is_empty());
}

#[test]
fn req_rnd_037_a_model_is_drawn_whole_or_left_out() {
    let mut caller = require_gpu!(caller());
    let mut scene = SceneDocument::new("Models");
    let color =
        |color: [f32; 4]| serde_json::json!({"pbrMetallicRoughness": {"baseColorFactor": color}});
    // A model with two materials takes two rows.
    let materials = [color([0.8, 0.1, 0.1, 1.0]), color([0.1, 0.1, 0.8, 1.0])];
    let model = models::write_gltf(
        "scene_missing",
        serde_json::json!({ "materials": materials }),
    );
    scene
        .spawn("Model")
        .position(0.0, 1.0, 0.0)
        .mesh_asset(&model)
        .build();
    caller.show(&scene);
    let whole = caller.draw(1);

    caller.renderer.set_room(Some(1));
    let nothing = caller.draw(1);
    assert_eq!(caller.renderer.left_out(), [named(&scene, "Model")]);
    caller.show(&SceneDocument::new("Empty"));
    assert!(caller.draw(1) == nothing, "a part of the model is drawn");

    caller.renderer.set_room(Some(2));
    caller.show(&scene);
    assert!(caller.draw(1) == whole, "there is room for both parts");
}
