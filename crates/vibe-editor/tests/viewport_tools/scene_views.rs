//! Per-scene views through the same tab, projection, save and project paths as the shell.

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;
use vibe_editor::session::SaveOutcome;
use vibe_editor::viewport::{AxisView, OrbitCamera};

fn tab(s: &EditorSession) -> u64 {
    s.scenes.active_scene().expect("active tab").tab_id()
}

fn same(a: &OrbitCamera, b: &OrbitCamera) {
    assert_eq!(
        (a.two_d, a.orthographic, a.axis_view()),
        (b.two_d, b.orthographic, b.axis_view())
    );
    assert!(a.target.abs_diff_eq(b.target, 1e-5));
    assert!((a.yaw - b.yaw).abs() <= 1e-5 && (a.pitch - b.pitch).abs() <= 1e-5);
    assert!((a.distance - b.distance).abs() <= 1e-5 * b.distance.max(1.0));
}

fn start(dir: &TempDir, name: &str) -> EditorSession {
    let root = dir.path().join(name);
    if !root.exists() {
        vibe_editor::project::ProjectState::create(&root, name).expect("create project");
    }
    let mut s = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
    s.open_project(&root).expect("open project");
    s
}

fn save(s: &mut EditorSession, id: u64, name: &str) -> PathBuf {
    let path = s
        .project
        .as_ref()
        .expect("project")
        .root
        .join(format!("{name}.vscene"));
    assert_eq!(
        s.save_scene_as(id, &path, Instant::now()),
        SaveOutcome::Saved
    );
    path
}

fn state(dir: &TempDir) -> PathBuf {
    dir.path().join("Game/.vibe/Saved/scene_views.json")
}

fn read(file: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(file).expect("saved state")).expect("json")
}

#[test]
fn req_editor_282_tabs_and_projection_menu_restore_each_view() {
    let dir = TempDir::new().expect("dir");
    let mut s = session(&dir, &[]);
    s.camera.orbit(50., 15., 0.01);
    let first = s.camera.clone();
    s.new_scene();
    s.camera.distance = 35.;
    let mut h = harness(s);
    two_d::choose(&mut h, "2D");
    h.get_by_label("Scene Untitled Scene").click();
    h.run();
    same(&h.state().session.camera, &first);
    h.get_by_label("Scene Untitled Scene 2").click();
    h.run();
    assert!(h.state().session.camera.two_d);
    two_d::choose(&mut h, "Orthographic");
    assert!(h.state().session.camera.orthographic);
    assert_eq!(h.state().session.camera.distance, 35.);
}

#[test]
fn req_editor_282_each_tab_keeps_its_views_and_shares_speed() {
    let dir = TempDir::new().expect("dir");
    let mut s = session(&dir, &[]);
    let first = tab(&s);
    s.new_scene();
    let second = tab(&s);
    for axis in [
        AxisView::Top,
        AxisView::Bottom,
        AxisView::Left,
        AxisView::Right,
        AxisView::Front,
        AxisView::Back,
    ] {
        assert!(s.activate_scene(first));
        s.camera.orthographic = true;
        s.camera.look_along(axis);
        let before = s.camera.clone();
        assert!(s.activate_scene(second));
        same(&s.camera, &OrbitCamera::default());
        s.camera.speed = 25.;
        assert!(s.activate_scene(first));
        same(&s.camera, &before);
        assert_eq!(s.camera.speed, 25.);
    }
    s.camera.focus_on(Vec3::new(1., 2., 3.));
    s.camera.zoom(-1., 1.);
    assert!(s.set_2d(true));
    assert_eq!(s.camera.target, Vec3::new(1., 2., 0.));
    assert!((s.camera.orthographic_height() - 16.56854).abs() < 1e-5);
    s.camera.pan_in_plane(glam::Vec2::new(12., 15.), 300.);
    let plane = s.camera.clone();
    s.new_daylight_scene();
    same(&s.camera, &OrbitCamera::default());
    assert_eq!(s.camera.speed, 25.);
    assert!(s.activate_scene(first));
    same(&s.camera, &plane);
}

#[test]
fn req_editor_282_restart_keeps_both_modes_and_the_active_tab() {
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    let mut views = Vec::new();
    for i in 1..=3 {
        s.new_scene();
        s.camera.target.x = i as f32;
        s.camera.distance = 10. * i as f32;
        s.camera.orthographic = true;
        s.camera.look_along(AxisView::Bottom);
        let orbit = s.camera.clone();
        s.set_2d(true);
        s.camera.target.y = 7.;
        let plane = s.camera.clone();
        s.set_2d(i != 1);
        let id = tab(&s);
        let file = save(&mut s, id, &format!("Level{i}"));
        views.push((file, orbit, plane, id));
    }
    assert!(s.activate_scene(views[1].3));
    s.camera.distance = 37.;
    views[1].2.distance = 37.;
    s.remember_open_scenes();
    EditorShell::new(s).store_layout();
    let mut s = start(&dir, "Game");
    same(&s.camera, &views[1].2);
    for (file, orbit, plane, _) in views {
        assert!(s.open_scene(&file));
        s.set_2d(false);
        same(&s.camera, &orbit);
        s.set_2d(true);
        same(&s.camera, &plane);
    }
}

#[test]
fn req_editor_282_save_as_and_tab_switch_write_without_changing_the_document() {
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    s.new_scene();
    let a = tab(&s);
    let old = save(&mut s, a, "Old");
    let original = std::fs::read(&old).expect("scene");
    s.camera.fly(Vec3::Y);
    let before = s.camera.clone();
    s.new_scene();
    assert_eq!(
        read(&state(&dir))["orbit"]["Old.vscene"]["target"][1],
        before.target.y
    );
    s.camera.pan(5., 10., 0.2);
    let active = s.camera.clone();
    let other = save(&mut s, a, "Copy");
    same(&s.camera, &active);
    assert!(s.activate_scene(a));
    same(&s.camera, &before);
    s.camera.distance = 30.;
    let copy = s.camera.clone();
    assert!(!s.can_undo() && !s.scenes.active_scene().expect("scene").is_dirty());
    assert_eq!(std::fs::read(&old).expect("scene"), original);
    let bytes = std::fs::read(state(&dir)).expect("state");
    assert_eq!(
        s.save_scene_as(a, dir.path(), Instant::now()),
        SaveOutcome::Failed
    );
    assert_eq!(std::fs::read(state(&dir)).expect("state"), bytes);
    assert!(s.close_scene(a));
    assert!(s.open_scene(&other));
    same(&s.camera, &copy);
    assert!(s.open_scene(&old));
    same(&s.camera, &before);
}

#[test]
fn req_editor_282_quit_in_play_and_stop_keep_the_edit_view() {
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    s.new_scene();
    let id = tab(&s);
    let level = save(&mut s, id, "Level");
    s.camera.distance = 42.;
    assert!(s.play());
    s.camera.distance = 99.;
    assert!(s.stop());
    assert_eq!(s.camera.distance, 42.);
    s.camera.distance = 43.;
    assert!(s.play());
    s.camera.distance = 90.;
    EditorShell::new(s).store_layout();
    let mut s = start(&dir, "Game");
    assert!(s.open_scene(&level));
    assert_eq!(s.camera.distance, 43.);
}

#[test]
fn req_editor_282_outside_files_and_other_projects_do_not_share_views() {
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    s.new_scene();
    let external = dir.path().join("Outside.vscene");
    assert_eq!(
        s.save_active_scene_as(&external, Instant::now()),
        SaveOutcome::Saved
    );
    s.set_2d(true);
    s.new_scene();
    assert!(!state(&dir).exists());
    let id = tab(&s);
    let level = save(&mut s, id, "Level");
    s.camera.distance = 96.;
    let root = dir.path().join("Other");
    vibe_editor::project::ProjectState::create(&root, "Other").expect("project");
    let file = root.join("Level.vscene");
    std::fs::copy(&level, &file).expect("same scene");
    s.switch_project(&root).expect("change project");
    assert!(s.open_scene(&file));
    same(&s.camera, &OrbitCamera::default());
    s.switch_project(&dir.path().join("Game")).expect("return");
    assert_eq!(s.camera.distance, 96.);
}

fn camera_file(dir: &TempDir, height: Option<f32>) -> PathBuf {
    use vibe_renderer::{Camera, Projection};
    let mut scene = vibe_scene::SceneDocument::new("Camera");
    let mut lens = Camera::default();
    if let Some(height) = height {
        lens.projection = Projection::Orthographic {
            height,
            near: 0.1,
            far: 1000.,
        };
    }
    lens.is_active = true;
    scene
        .spawn("Eye")
        .position_vec(Vec3::new(4., 3., 15.))
        .camera(lens)
        .build();
    scene.metadata.insert("editor_view".into(), "2d".into());
    let file = dir.path().join("Game/Eye.vscene");
    write(&file, &scene);
    file
}

fn write(path: &Path, value: &impl serde::Serialize) {
    std::fs::create_dir_all(path.parent().expect("folder")).expect("create folder");
    std::fs::write(path, serde_json::to_vec(value).expect("json")).expect("write");
}

#[test]
fn req_editor_282_first_visits_clamp_height_and_start_3d_at_the_eye() {
    for (height, expected) in [
        (None, 8.28427),
        (Some(0.1), 0.414_214),
        (Some(8.), 8.),
        (Some(1000.), 414.21356),
    ] {
        let dir = TempDir::new().expect("dir");
        let mut s = start(&dir, "Game");
        let file = camera_file(&dir, height);
        s.new_scene();
        s.set_2d(true);
        s.camera.distance = 100.;
        assert!(s.open_scene(&file));
        assert!(s.is_2d());
        assert_eq!(s.camera.target, Vec3::new(4., 3., 0.));
        assert!((s.camera.orthographic_height() - expected).abs() < 1e-4);
        s.camera.pan_in_plane(glam::Vec2::ONE, 300.);
        let plane = s.camera.clone();
        s.set_2d(false);
        assert_eq!(s.camera.target, Vec3::new(4., 3., 5.));
        assert_eq!(s.camera.distance, 10.);
        assert!(!s.camera.orthographic);
        s.set_2d(true);
        EditorShell::new(s).store_layout();
        same(&start(&dir, "Game").camera, &plane);
    }
}

#[test]
fn req_editor_282_old_modes_round_trip_and_deleted_files_are_pruned() {
    #[derive(serde::Deserialize)]
    struct Legacy {
        scenes: std::collections::BTreeMap<PathBuf, String>,
    }
    let dir = TempDir::new().expect("dir");
    drop(start(&dir, "Game"));
    let file = camera_file(&dir, None);
    write(
        &state(&dir),
        &serde_json::json!({"scenes":{"Eye.vscene":"3d","Gone.vscene":"2d"}}),
    );
    let mut s = start(&dir, "Game");
    assert!(s.open_scene(&file));
    assert!(!s.is_2d());
    assert_eq!(s.camera.target, Vec3::new(4., 3., 5.));
    s.set_2d(true);
    assert_eq!(s.camera.target, Vec3::new(4., 3., 0.));
    let old: Legacy = serde_json::from_value(read(&state(&dir))).expect("old reader");
    assert_eq!(old.scenes.len(), 1);
    assert_eq!(old.scenes[Path::new("Eye.vscene")], "2d");
}

#[test]
fn req_editor_282_bad_views_are_ignored_one_by_one() {
    use serde_json::json;
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    s.new_scene();
    s.camera.distance = 22.;
    let id = tab(&s);
    let a = save(&mut s, id, "A");
    s.set_2d(true);
    s.camera.target.x = 5.;
    s.set_2d(false);
    s.new_scene();
    s.camera.distance = 33.;
    let id = tab(&s);
    let b = save(&mut s, id, "B");
    let original = read(&state(&dir));
    for (field, bad) in [
        ("target", json!([1e39, 0, 0])),
        ("yaw", json!("bad")),
        ("distance", json!(0)),
        ("distance", json!(1e30)),
        ("pitch", json!(1.75)),
        ("projection", json!("Unknown")),
        ("pitch", json!(null)),
    ] {
        let mut state_file = original.clone();
        let entry = &mut state_file["orbit"]["A.vscene"];
        if bad.is_null() {
            entry.as_object_mut().expect("orbit").remove(field);
        } else {
            entry[field] = bad;
        }
        write(&state(&dir), &state_file);
        let mut fresh = start(&dir, "Game");
        assert!(fresh.open_scene(&a));
        same(&fresh.camera, &OrbitCamera::default());
        fresh.set_2d(true);
        assert_eq!(fresh.camera.target.x, 5.);
        assert!(fresh.open_scene(&b));
        assert_eq!(fresh.camera.distance, 33.);
    }
    let mut damaged = original;
    damaged["plane"]["A.vscene"]["height"] = json!(999.);
    write(&state(&dir), &damaged);
    let mut fresh = start(&dir, "Game");
    assert!(fresh.open_scene(&a));
    assert_eq!(fresh.camera.distance, 22.);
    fresh.set_2d(true);
    assert_eq!(fresh.camera.distance, 22.);
    assert_eq!(fresh.camera.target.x, 0.);
}

#[test]
fn req_editor_282_unreadable_state_uses_the_scene_mode_and_first_view() {
    let dir = TempDir::new().expect("dir");
    drop(start(&dir, "Game"));
    let file = camera_file(&dir, None);
    let path = state(&dir);
    std::fs::create_dir_all(path.parent().expect("folder")).expect("saved folder");
    std::fs::write(path, "{").expect("broken file");
    let mut s = start(&dir, "Game");
    assert!(s.open_scene(&file));
    assert!(s.is_2d());
    assert_eq!(s.camera.target, Vec3::new(4., 3., 0.));
    assert_eq!(s.camera.distance, 10.);
}

#[test]
fn req_editor_282_disabled_and_zero_direction_cameras_are_skipped() {
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    let file = camera_file(&dir, None);
    let mut scene: vibe_scene::SceneDocument = serde_json::from_value(read(&file)).expect("scene");
    scene.entities[0].enabled = false;
    write(&file, &scene);
    assert!(s.open_scene(&file));
    same(&s.camera, &OrbitCamera::two_d_start());
    s.set_2d(false);
    same(&s.camera, &OrbitCamera::default());
    scene.entities[0].enabled = true;
    scene.entities[0].transform.scale.z = 0.;
    let other = file.with_file_name("Zero.vscene");
    write(&other, &scene);
    assert!(s.open_scene(&other));
    same(&s.camera, &OrbitCamera::two_d_start());
    s.set_2d(false);
    same(&s.camera, &OrbitCamera::default());
}

#[test]
fn req_editor_282_save_as_replaces_both_old_views_at_the_destination() {
    let dir = TempDir::new().expect("dir");
    let mut s = start(&dir, "Game");
    s.new_scene();
    s.camera.distance = 115.;
    s.set_2d(true);
    s.camera.target.x = 8.;
    let prior = tab(&s);
    save(&mut s, prior, "Level");
    assert!(s.close_scene(prior));
    s.new_scene();
    let replacement = tab(&s);
    s.camera.distance = 15.;
    let path = save(&mut s, replacement, "Level");
    assert!(read(&state(&dir))["plane"].get("Level.vscene").is_none());
    s.camera.distance = 25.;
    assert!(s.save_project());
    assert_eq!(read(&state(&dir))["orbit"]["Level.vscene"]["distance"], 25.);
    assert!(s.close_scene(replacement));
    assert!(s.open_scene(&path));
    assert!(!s.is_2d());
    assert!(s.set_2d(true));
    assert_eq!(s.camera.target, Vec3::ZERO);
    assert_eq!(s.camera.distance, 25.);
}
