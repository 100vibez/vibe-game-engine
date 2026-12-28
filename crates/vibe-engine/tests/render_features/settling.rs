//! A scene renderer says when its picture has settled (REQ-RND-053).

use serde_json::json;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::{
    AutoExposure, Exposure, IndirectLight, RenderConfig, SceneFilm, Skybox, Smoothing,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::{matte, sun_light};
use crate::models::write_gltf;
use crate::scene_renderer::{eye, lens, Caller};

/// More pictures than any effect of the engine needs to settle.
const AT_MOST: u32 = 2000;

/// The pictures within which a scene without surfaces settles: the 32 of temporal smoothing,
/// and room for the scene of the probes' rays, which is prepared on another thread.
const SETTLES_WITHIN: u32 = 64;

/// A floor, a box and the sun. The floor is small, so that the probes of indirect light
/// that cover the scene are measured in the fewest pictures: up to 1024 probes are measured
/// in one picture, and each is measured 100 times.
fn scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Settling");
    let floor = scene.spawn_plane().scale(4.0, 1.0, 4.0);
    floor.material(matte(0.5, 0.5, 0.5)).build();
    let cube = scene.spawn_cube().position(0.0, 0.5, 0.0);
    cube.material(matte(0.8, 0.3, 0.2)).build();
    let sun = scene
        .spawn("Sun")
        .component("DirectionalLight", &sun_light());
    sun.build();
    scene
}

/// A renderer that shows `scene` from the eye of the tests. `None` without a GPU.
fn caller(config: RenderConfig, scene: &SceneDocument) -> Option<Caller> {
    let mut caller = Caller::new(config)?;
    caller.show(scene);
    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    Some(caller)
}

/// The pictures that the renderer draws until it has settled.
fn pictures_to_settle(caller: &mut Caller) -> u32 {
    let mut pictures = 0;
    while !caller.renderer.is_settled() {
        assert!(pictures < AT_MOST, "not settled after {AT_MOST} pictures");
        caller.draw(1);
        pictures += 1;
    }
    pictures
}

/// Criteria 1, 2 and 6: settled after one picture without effects over time; a call that
/// changes nothing keeps it settled, a change of the camera, the scene or the size does not.
#[test]
fn req_rnd_053_a_change_makes_the_picture_unsettled() {
    let shown = scene();
    let Some(mut caller) = caller(RenderConfig::default(), &shown) else {
        return;
    };
    assert!(!caller.renderer.is_settled(), "before the first picture");
    assert_eq!(pictures_to_settle(&mut caller), 1);

    let (position, rotation) = eye();
    caller.renderer.look_from(position, rotation, lens());
    caller.show(&shown);
    assert!(caller.renderer.is_settled(), "nothing changed");

    caller
        .renderer
        .look_from(position + Vec3::X, rotation, lens());
    assert!(!caller.renderer.is_settled(), "the camera moved");
    assert_eq!(pictures_to_settle(&mut caller), 1);

    let mut moved = shown.clone();
    moved.entities[1].transform.position.x = 1.0;
    caller.show(&moved);
    assert!(!caller.renderer.is_settled(), "the scene changed");
    assert_eq!(pictures_to_settle(&mut caller), 1);

    caller.renderer.resize(128, 72);
    assert!(!caller.renderer.is_settled(), "the size changed");
    assert_eq!(pictures_to_settle(&mut caller), 1);
}

/// REQ-RND-101, criterion 9: a picture of another height has settled when it has its own
/// grains. A program that stops drawing then, as the editor does, shows no old ones.
#[test]
fn req_rnd_101_a_picture_of_another_height_settles_with_its_own_grains() {
    let mut film = scene();
    let grain = SceneFilm {
        grain: 0.2,
        ..Default::default()
    };
    film.spawn("Film").component("SceneFilm", &grain).build();
    let Some(mut caller) = caller(RenderConfig::default(), &film) else {
        return;
    };
    assert_eq!(pictures_to_settle(&mut caller), 1, "the first tile");
    caller.renderer.resize(128, 72);
    assert_eq!(pictures_to_settle(&mut caller), 4, "one step in each");
    caller.renderer.resize(256, 72);
    assert_eq!(pictures_to_settle(&mut caller), 1, "the same height");
}

/// Criteria 3 and 7: temporal smoothing settles after 32 pictures; a new configuration
/// starts again, the same one does not.
#[test]
fn req_rnd_053_temporal_smoothing_settles_after_32_pictures() {
    let Some(mut caller) = caller(RenderConfig::default(), &scene()) else {
        return;
    };
    caller.draw(1);
    let temporal = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };

    assert!(caller.renderer.configure(temporal.clone()));
    assert!(!caller.renderer.configure(temporal.clone()));
    assert_eq!(caller.renderer.config(), &temporal);
    assert_eq!(pictures_to_settle(&mut caller), 32);
}

/// Criterion 4: the probes keep the picture unsettled while they measure, and again after
/// the scene changed.
#[test]
fn req_rnd_053_the_probes_keep_it_unsettled_while_they_measure() {
    let probes = RenderConfig {
        indirect_light: IndirectLight::Probes,
        ..Default::default()
    };
    let shown = scene();
    let Some(mut caller) = caller(probes, &shown) else {
        return;
    };
    let first = pictures_to_settle(&mut caller);
    assert!(first > 10, "the probes measured for {first} pictures");

    let mut moved = shown.clone();
    moved.entities[1].transform.position.x = 1.0;
    caller.show(&moved);
    let again = pictures_to_settle(&mut caller);
    assert!(again > 10, "the probes measured again for {again} pictures");
}

/// Criterion 5: adapting exposure settles after the time of its slower speed.
#[test]
fn req_rnd_053_adapting_exposure_settles_after_its_time() {
    let adapting = AutoExposure {
        speed_to_bright: 4.0,
        speed_to_dark: 2.0,
        ..Default::default()
    };
    let config = RenderConfig {
        exposure: Exposure::Adapting(adapting),
        ..Default::default()
    };
    let Some(mut caller) = caller(config, &scene()) else {
        return;
    };
    // 5.5 seconds at a speed of 1, so 2.75 seconds at the slower speed of 2, at 60 pictures
    // a second.
    let pictures = pictures_to_settle(&mut caller);
    assert!((164..=166).contains(&pictures), "{pictures}");
}

/// Criterion 8: a scene without surfaces, shown while the probes still measure the scene
/// before it, settles as soon as temporal smoothing does, and stays settled (issue #791).
#[test]
fn req_rnd_053_a_scene_without_surfaces_settles_while_the_probes_measured() {
    let probes = RenderConfig {
        indirect_light: IndirectLight::Probes,
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };
    let Some(mut caller) = caller(probes, &scene()) else {
        return;
    };
    caller.draw(5);
    assert!(!caller.renderer.is_settled(), "the probes measure");

    let mut daylight = SceneDocument::new("Daylight");
    let sun = daylight.spawn("Sun");
    sun.component("DirectionalLight", &sun_light()).build();
    let sky = daylight.spawn("Sky");
    sky.component("Skybox", &Skybox::procedural()).build();
    caller.show(&daylight);
    let pictures = pictures_to_settle(&mut caller);
    assert!(
        pictures <= SETTLES_WITHIN,
        "settled after {pictures} pictures"
    );
    for picture in 0..100 {
        caller.draw(1);
        assert!(caller.renderer.is_settled(), "unsettled again at {picture}");
    }
}

/// While one level of detail gives way to another the picture has not settled, and a viewport
/// that draws only until it has does not stay in the middle of it (REQ-RND-155).
#[test]
fn req_rnd_155_a_change_of_level_is_waited_for() {
    // Two squares of 2 m, and nothing below half of the height of the picture.
    let nodes = json!([{"mesh": 0, "name": "sign_LOD0"}, {"name": "sign_LOD1"}]);
    let content = json!({
        "scenes": [{"nodes": [0, 1]}], "nodes": nodes,
        "materials": [{"emissiveFactor": [1, 1, 1]}, {"emissiveFactor": [1, 1, 1]}]
    });
    let mut sign = SceneDocument::new("Sign");
    let model = write_gltf("sign_with_levels", content);
    sign.spawn("Sign").mesh_asset(&model).build();
    let Some(mut caller) = caller(RenderConfig::default(), &sign) else {
        return;
    };
    let look_from = |caller: &mut Caller, z: f32| {
        caller
            .renderer
            .look_from(Vec3::Z * z, Quat::IDENTITY, lens());
        pictures_to_settle(caller)
    };
    look_from(&mut caller, 8.5);
    let triangles = |caller: &Caller| caller.renderer.frame_counts().camera.triangles;
    assert_eq!(triangles(&caller), 4);
    let pictures = look_from(&mut caller, 10.0);
    assert!((5..60).contains(&pictures), "after {pictures} pictures");
    assert_eq!(triangles(&caller), 0);
}
