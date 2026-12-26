//! Model geometry is handed to the editor by the same cooking path as the game.
use super::*;
use serde_json::json;
use std::time::{Duration, Instant};
use vibe_scene::ComponentData;

pub(in crate::session) fn triangle(path: &Path) {
    // Triangle at (0,0,0), (1,0,0), (0,1,0) placed by a node at x=2.
    let bytes: Vec<u8> = [0_f32, 0., 0., 1., 0., 0., 0., 1., 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    std::fs::write(path.with_extension("bin"), bytes).expect("buffer");
    let doc = json!({
        "asset":{"version":"2.0"},
        "buffers":[{"uri":"shape.bin","byteLength":36}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0,"translation":[2.,0.,0.]}],
        "scenes":[{"nodes":[0]}],"scene":0
    });
    std::fs::write(path, doc.to_string()).expect("model");
}

#[test]
fn req_editor_280_model_wire_waits_then_shows_the_placed_mesh_and_disappears_on_loss() {
    let dir = tempfile::tempdir().expect("private session");
    let path = dir.path().join("shape.gltf");
    triangle(&path);
    let mut session = EditorSession::with_preferences_path(dir.path().join("prefs"));
    session.new_scene();
    session.create_entity("Model collider");
    let entity = &mut session.active_document_mut().expect("scene").entities[0];
    let id = entity.id;
    entity.components.insert(
        "Collider".to_owned(),
        ComponentData(json!({
            "shape":{"ModelTriMesh":{"model":path}},
            "local_position":[1.,0.,0.]
        })),
    );
    session.set_selection(vec![id]);
    assert!(session.prepare_collider_previews());
    let start = Instant::now();
    while session.prepare_collider_previews() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    let preview = &session.collider_previews()[0];
    let WireStatus::Ready(edges) = &preview.status else {
        panic!("model was not cooked")
    };
    assert_eq!(edges.len(), 3);
    assert!(edges
        .iter()
        .flatten()
        .all(|p| preview.pose.transform_point3(*p).x >= 3.));
    std::fs::remove_file(path).expect("remove model");
    assert!(!session.prepare_collider_previews());
    assert!(matches!(
        session.collider_previews()[0].status,
        WireStatus::Failed
    ));
}
