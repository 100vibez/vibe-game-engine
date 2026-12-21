//! REQ-EDITOR-287. Exercise the buttons through the windowless editor.
use std::path::Path;
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use glam::{Quat, Vec3};
use image::{codecs::hdr::HdrEncoder, Rgb};
use serde_json::json;
use tempfile::TempDir;
use vibe_assets::HdrLoader;
use vibe_editor::session::{direction_from_angles, EditorSession};
use vibe_editor::shell::EditorShell;
use vibe_renderer::PictureSun;
use vibe_scene::{EntityData, SceneDocument};

use crate::support::{harness_of, Shell};

pub(crate) const SET: &str = "Set Sun from Sky";
pub(crate) const TURN: &str = "Turn Sky to Sun";

/// A half-degree disc, including where the picture wraps or all longitudes meet.
pub(crate) fn picture(path: &Path, suns: &[(f64, f64)]) {
    let (w, h) = (1440, 720);
    let mut pixels = vec![Rgb([1.0; 3]); w * h];
    for &(a, e) in suns {
        draw_disc(&mut pixels, w, h, a, e);
    }
    let file = std::fs::File::create(path).expect("picture file");
    HdrEncoder::new(std::io::BufWriter::new(file))
        .encode(&pixels, w, h)
        .expect("encoded");
}

fn draw_disc(pixels: &mut [Rgb<f32>], w: usize, h: usize, a: f64, e: f64) {
    for y in 0..h {
        let elevation = 90.0 - (y as f64 + 0.5) * 0.25;
        if (elevation - e).abs() > 0.25 {
            continue;
        }
        for x in 0..w {
            let bearing = (x as f64 + 0.5) * 0.25 - 180.0;
            let (s, c) = elevation.to_radians().sin_cos();
            let dot = s * e.to_radians().sin()
                + c * e.to_radians().cos() * (bearing - a).to_radians().cos();
            if dot >= 0.25_f64.to_radians().cos() {
                pixels[y * w + x] = Rgb([10000.0; 3]);
            }
        }
    }
}

fn close(a: Vec3, b: Vec3) {
    let angle = a.cross(b).length().atan2(a.dot(b)).to_degrees();
    assert!(angle <= 0.01, "{a:?} vs {b:?}: {angle}");
}

#[test]
fn req_editor_287_the_sun_of_the_picture_has_its_direction() {
    let dir = TempDir::new().expect("folder");
    let file = dir.path().join("sky.hdr");
    for (a, e) in [
        (0., 30.),
        (36., 24.),
        (170., 10.),
        (-170., 60.),
        (90., 85.),
        (180., 0.),
    ] {
        picture(&file, &[(a, e)]);
        let hdr = HdrLoader::load(&file).expect("picture");
        let PictureSun::Direction(v) = PictureSun::find(hdr.width, &hdr.data) else {
            panic!("one sun")
        };
        close(v, -direction_from_angles(e as f32, a as f32));
        for lux in [0., 14000.] {
            let mut s = session(&dir, &[(a, e)], 0., Vec3::NEG_Y);
            let d = s.active_document_mut().expect("scene");
            d.entities[1].components.get_mut("Skybox").expect("sky").0["illuminance"] = json!(lux);
            let mut h = environment(s);
            click(&mut h, SET);
            close(direction(&h), -v);
        }
    }
}

pub(crate) fn pair(doc: &mut SceneDocument, path: &Path, rotation: f32, light: Vec3) {
    doc.add_entity(
        EntityData::new("Sun").with_component(
            "DirectionalLight",
            json!({
                "direction":light, "intensity":35000.0, "cast_shadows":true, "color":[0.9,0.8,0.7]
            })
            .into(),
        ),
    );
    doc.add_entity(
        EntityData::new("Sky").with_component(
            "Skybox",
            json!({
                "picture":path,"rotation":rotation,"illuminance":500.0,"intensity":1.5
            })
            .into(),
        ),
    );
}

fn session(dir: &TempDir, suns: &[(f64, f64)], rotation: f32, light: Vec3) -> EditorSession {
    let path = dir.path().join("sky.hdr");
    picture(&path, suns);
    let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
    session.new_scene();
    pair(
        session.active_document_mut().expect("scene"),
        &path,
        rotation,
        light,
    );
    session
}

pub(crate) fn environment(session: EditorSession) -> Shell {
    let mut h = harness_of(EditorShell::new(session));
    h.get_by_label("Environment").click();
    wait(&mut h);
    h
}

fn wait(h: &mut Shell) {
    let start = Instant::now();
    loop {
        h.run();
        if h.query_all_by_label("Reading sky picture…").count() == 0 {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn disabled(h: &Shell, label: &str) -> bool {
    h.query_all_by_label(label)
        .next()
        .expect("button")
        .accesskit_node()
        .is_disabled()
}

pub(crate) fn click(h: &mut Shell, label: &str) {
    assert!(!disabled(h, label), "{label}");
    h.query_all_by_label(label)
        .next()
        .expect("button")
        .scroll_to_me();
    h.run();
    h.query_all_by_label(label).next().expect("button").click();
    h.run();
}

fn doc(h: &Shell) -> &SceneDocument {
    h.state().session.active_document().expect("scene")
}
fn steps(h: &Shell) -> usize {
    h.state()
        .session
        .scenes
        .active_scene()
        .expect("tab")
        .command_history()
        .undo_count()
}
fn direction(h: &Shell) -> Vec3 {
    let value = &doc(h).find_entity_by_name("Sun").expect("light").components["DirectionalLight"].0
        ["direction"];
    serde_json::from_value(value.clone()).expect("vector")
}
fn rotation(h: &Shell) -> f64 {
    doc(h).find_entity_by_name("Sky").expect("sky").components["Skybox"].0["rotation"]
        .as_f64()
        .expect("angle")
}

#[test]
fn req_editor_287_set_sun_from_sky_points_the_light_at_the_picture_sun() {
    let dir = TempDir::new().expect("folder");
    for r in [0., 179.17, -92.7] {
        let mut s = session(&dir, &[(36., 24.)], r, Vec3::NEG_Y);
        let doc = s.active_document_mut().expect("scene");
        let mut parent = EntityData::new("Parent");
        let q =
            Quat::from_rotation_y(90_f32.to_radians()) * Quat::from_rotation_x(30_f32.to_radians());
        parent.transform.rotation = q;
        doc.entities[0].parent = Some(parent.id);
        let local = Quat::from_rotation_z(0.35);
        doc.entities[0].transform.rotation = local;
        doc.entities[1].components.get_mut("Skybox").expect("sky").0["illuminance"] =
            json!(if r == 0. { 0. } else { 500. });
        doc.add_entity(parent);
        let mut h = environment(s);
        click(&mut h, SET);
        close(
            q * local * direction(&h),
            direction_from_angles(24., 36. - r),
        );
    }
}

#[test]
fn req_editor_287_turn_sky_to_sun_puts_the_picture_sun_at_the_light() {
    let dir = TempDir::new().expect("folder");
    let mut s = session(
        &dir,
        &[(170., 10.)],
        99.,
        direction_from_angles(15.26, -170.),
    );
    let doc = s.active_document_mut().expect("scene");
    let mut parent = EntityData::new("Sky parent");
    parent.transform.rotation = Quat::from_rotation_x(1.0);
    doc.entities[1].parent = Some(parent.id);
    doc.add_entity(parent);
    let mut h = environment(s);
    click(&mut h, TURN);
    assert!((rotation(&h) + 20.).abs() < 0.01);
    assert!(
        h.query_all_by_label("Sky elevation minus sun elevation: -5.3°")
            .count()
            > 0
    );
}

#[test]
fn req_editor_287_each_action_is_one_step_and_undo_restores_it() {
    let dir = TempDir::new().expect("folder");
    for label in [SET, TURN] {
        let mut s = session(&dir, &[(36., 24.)], 42., direction_from_angles(5., 87.));
        let id = s.active_document().expect("scene").entities[0].id;
        s.set_selection(vec![id]);
        let mut h = environment(s);
        let tab = h.state().session.scenes.active_index();
        let before = doc(&h).to_json().expect("before");
        let count = steps(&h);
        click(&mut h, label);
        let scene = h.state().session.scenes.active_scene().expect("tab");
        assert_eq!(scene.command_history().undo_description(), Some(label));
        let after = doc(&h).to_json().expect("after");
        assert_ne!(before, after);
        click(&mut h, label);
        assert_eq!(steps(&h), count + 1);
        assert_eq!(h.state().session.selection(), [id]);
        assert_eq!(h.state().session.scenes.active_index(), tab);
        assert!(h.state_mut().session.undo());
        assert_eq!(doc(&h).to_json().expect("undo"), before);
        assert!(h.state_mut().session.redo());
        assert_eq!(doc(&h).to_json().expect("redo"), after);
    }
}

pub(crate) fn unavailable(h: &Shell, reason: &str) {
    for label in [SET, TURN] {
        assert!(disabled(h, label));
    }
    assert!(h.query_all_by_label(reason).count() > 0, "{reason}");
}

#[test]
fn req_editor_287_the_sun_of_the_picture_can_be_missing_or_ambiguous() {
    let dir = TempDir::new().expect("folder");
    let mut h = environment(session(&dir, &[], 0., Vec3::NEG_X));
    unavailable(&h, "No sun found in the sky picture");
    picture(&dir.path().join("sky.hdr"), &[(0., 30.), (90., 30.)]);
    wait(&mut h);
    unavailable(&h, "More than one possible sun in the sky picture");
    std::fs::write(dir.path().join("sky.hdr"), b"#?RADIANCE\ntruncated").expect("bad HDR");
    wait(&mut h);
    unavailable(&h, "Sky picture could not be loaded");
    assert_eq!(steps(&h), 0);
}

#[test]
fn req_editor_287_each_action_says_why_it_alone_cannot_be_done() {
    let dir = TempDir::new().expect("folder");
    for (e, light, set, turn) in [
        (0., Vec3::NEG_X, true, true),
        (-10., Vec3::NEG_X, false, true),
        (-90., Vec3::NEG_X, false, false),
        (90., Vec3::NEG_X, true, false),
        (30., Vec3::Y, true, false),
        (30., Vec3::NEG_Y, true, false),
    ] {
        let mut h = environment(session(&dir, &[(36., e)], 0., light));
        assert_eq!(disabled(&h, SET), !set);
        assert_eq!(disabled(&h, TURN), !turn);
        if !set {
            assert!(
                h.query_all_by_label("Picture sun is below the horizon")
                    .count()
                    > 0
            );
        }
        if !turn {
            assert!(
                h.query_all_by_label("A vertical sun has no bearing")
                    .count()
                    > 0
            );
        }
        if set {
            click(&mut h, SET);
            close(direction(&h), direction_from_angles(e as f32, 36.));
        } else if turn {
            click(&mut h, TURN);
            assert!((rotation(&h) + 54.).abs() < 0.01);
        }
        assert_eq!(steps(&h), usize::from(set || turn));
    }
}

#[test]
fn req_editor_287_the_actions_follow_the_fields() {
    let dir = TempDir::new().expect("folder");
    let mut s = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    s.new_scene();
    s.add_sun();
    let mut h = environment(s);
    unavailable(&h, "Add a sky to the scene");
    h.state_mut().session.add_sky();
    h.run();
    unavailable(&h, "Choose an HDR sky picture");
    let mut s = session(&dir, &[(0., 30.)], 0., Vec3::X);
    s.active_document_mut().expect("scene").entities.remove(0);
    unavailable(&environment(s), "Add a sun to the scene");
    let s = session(&dir, &[(0., 30.)], 0., Vec3::X);
    std::fs::remove_file(dir.path().join("sky.hdr")).expect("remove");
    unavailable(&environment(s), "Sky picture could not be loaded");
}

#[test]
fn req_editor_287_the_actions_are_where_the_scene_sun_and_sky_are() {
    let dir = TempDir::new().expect("folder");
    let mut s = session(&dir, &[(0., 30.)], 30., Vec3::X);
    let doc = s.active_document_mut().expect("scene");
    for (name, key) in [("Other sky", "Skybox"), ("Other sun", "DirectionalLight")] {
        doc.add_entity(EntityData::new(name).with_component(key, json!({}).into()));
    }
    let ids: Vec<_> = doc.entities.iter().map(|e| e.id).collect();
    let mut h = harness_of(EditorShell::new(s));
    for (i, id) in ids.into_iter().enumerate() {
        h.state_mut().session.set_selection(vec![id]);
        wait(&mut h);
        if i >= 2 {
            unavailable(
                &h,
                if i == 2 {
                    "Scene sky: Sky"
                } else {
                    "Scene sun: Sun"
                },
            );
        } else {
            for label in [SET, TURN] {
                assert!(!disabled(&h, label));
            }
        }
    }
    h.get_by_label("Environment").click();
    h.run();
    for label in [SET, TURN] {
        assert_eq!(h.query_all_by_label(label).count(), 2);
    }
}

#[test]
fn req_editor_287_the_actions_change_nothing_else() {
    let dir = TempDir::new().expect("folder");
    let path = dir.path().join("test.vscene");
    let s = session(&dir, &[(36., 24.)], 27., Vec3::NEG_X);
    let before = s.active_document().expect("doc").to_json().expect("json");
    std::fs::write(&path, &before).expect("scene");
    for (label, i, kind, key) in [
        (SET, 0, "DirectionalLight", "direction"),
        (TURN, 1, "Skybox", "rotation"),
    ] {
        let mut s = EditorSession::with_preferences_path(dir.path().join("config.json"));
        assert!(s.open_scene(&path));
        let mut h = environment(s);
        let mut expected = doc(&h).clone();
        click(&mut h, label);
        let value = doc(&h).entities[i].components[kind].0[key].clone();
        expected.entities[i]
            .components
            .get_mut(kind)
            .expect("field")
            .0[key] = value;
        assert_eq!(
            doc(&h).to_json().expect("doc"),
            expected.to_json().expect("expected")
        );
        assert_eq!(std::fs::read_to_string(&path).expect("file"), before);
    }
}

fn courtyard(dir: &TempDir) -> EditorSession {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project");
    let mut s = EditorSession::with_preferences_path(dir.path().join("prefs.json"));
    assert!(s.open_scene(&root.join("Content/Scenes/Courtyard.vscene")));
    let env = s.scene_environment().expect("environment");
    let d = s.active_document_mut().expect("scene");
    let sky = &mut d
        .get_entity_mut(env.sky.expect("sky"))
        .expect("entity")
        .components
        .get_mut("Skybox")
        .expect("sky")
        .0;
    let path = std::env::var_os("VIBE_TEST_SKY_HDR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join(sky["picture"].as_str().expect("sky path")));
    sky["picture"] = json!(path);
    let id = env.sun.expect("sun");
    d.get_entity_mut(id)
        .expect("entity")
        .components
        .get_mut("DirectionalLight")
        .expect("light")
        .0["direction"] = json!(direction_from_angles(40., 276.87));
    s
}

#[test]
#[ignore = "needs the fetched demo HDR, see scripts/fetch_demo_content.py"]
fn req_editor_287_the_courtyard_sun() {
    let dir = TempDir::new().expect("folder");
    let s = courtyard(&dir);
    let env = s.scene_environment().expect("environment");
    let id = env.sun.expect("sun");
    let mut h = environment(s);
    click(&mut h, SET);
    let (e, a) = vibe_editor::session::angles_of_direction(direction(&h));
    assert!((e - 19.).abs() < 1. && (a - 216.87).abs() < 0.5, "{e} {a}");
    let d = h.state_mut().session.active_document_mut().expect("scene");
    d.get_entity_mut(id)
        .expect("entity")
        .components
        .get_mut("DirectionalLight")
        .expect("light")
        .0["direction"] = json!(direction_from_angles(24., 216.87));
    d.get_entity_mut(env.sky.expect("sky"))
        .expect("entity")
        .components
        .get_mut("Skybox")
        .expect("sky")
        .0["rotation"] = json!(-90.83);
    h.run();
    click(&mut h, TURN);
    assert!((rotation(&h) - 179.17).abs() < 0.5);
    assert!((-60..=-40).any(|tenths| {
        let residual = tenths as f32 / 10.;
        h.query_all_by_label(&format!(
            "Sky elevation minus sun elevation: {residual:.1}°"
        ))
        .next()
        .is_some()
    }));
}
