//! Local collider fields (REQ-EDITOR-280).
use super::*;

#[test]
fn req_editor_280_local_pose_fields_preserve_other_data_and_undo() {
    let dir = TempDir::new().expect("project");
    let start = json!({"shape":{"Box":{"half_extents":[0.5,0.25,0.125]}}, "unknown": 42});
    let mut harness = shell_with(&dir, "Collider", start.clone());
    assert_eq!(number(&harness, "Collider Local Position X"), 0.);
    type_number(&mut harness, "Collider Local Position X", "-1.25");
    type_number(&mut harness, "Collider Local Rotation Degrees Z", "90");
    let edited = component(&harness, "Collider");
    assert_eq!(edited["shape"], start["shape"]);
    assert_eq!(edited["unknown"], 42);
    assert_eq!(edited["local_position"], json!([-1.25, 0., 0.]));
    assert_eq!(edited["local_rotation_degrees"], json!([0., 0., 90.]));
    let (world, id, warnings) = spawn(&harness);
    assert!(
        warnings
            .iter()
            .all(|w| matches!(w.problem, vibe_scene::SpawnProblem::UnknownField(_))),
        "{warnings:?}"
    );
    let spawned = world.get::<Collider>(id).expect("collider");
    assert_eq!(spawned.local_position.x, -1.25);
    assert_eq!(spawned.local_rotation_degrees.z, 90.);
    assert!(harness.state_mut().session.undo());
    assert!(component(&harness, "Collider")
        .get("local_rotation_degrees")
        .is_none());
    assert!(harness.state_mut().session.undo());
    assert_eq!(component(&harness, "Collider"), start);
    assert!(harness.state_mut().session.redo());
    assert!(harness.state_mut().session.redo());
    assert_eq!(component(&harness, "Collider"), edited);
}
