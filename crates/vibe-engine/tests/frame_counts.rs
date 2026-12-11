//! The renderer counts its work in every frame (REQ-RND-013).
//!
//! The scenes are drawn offscreen and only the counts are compared; no picture is read.
//! Without a GPU adapter the tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

use vibe_engine::core::Transform;
use vibe_engine::math::{Quat, Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::mesh::PrimitiveType;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, DirectionalLight, Exposure, LampShadows, Material,
    MeshData, Occlusion, PointLight, QualityTier, Reflections, RenderConfig, Smoothing, SpotLight,
    SunShadows, Tonemapping,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const SIZE: u32 = 64;

/// The sphere of `mesh_sphere`.
const SPHERE: PrimitiveType = PrimitiveType::Sphere { subdivisions: 16 };

fn triangles(primitive: &PrimitiveType) -> u64 {
    MeshData::from_primitive(primitive).indices.len() as u64 / 3
}

fn grey() -> Material {
    Material {
        base_color: Vec4::new(0.5, 0.5, 0.5, 1.0),
        roughness: 0.9,
        ..Default::default()
    }
}

/// A camera that looks at cubes in a row in front of it, and a sun.
fn cubes(count: usize, sun_casts_shadows: bool) -> SceneDocument {
    let mut doc = SceneDocument::new("frame counts");
    doc.spawn("Camera")
        .position_vec(Vec3::new(0.0, 2.0, 10.0))
        .looking_at(Vec3::ZERO)
        .camera_perspective(60.0)
        .build();
    let down = Vec3::new(0.3, -1.0, 0.2).normalize();
    let sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(sun_casts_shadows);
    doc.spawn("Sun").component("DirectionalLight", &sun).build();
    for index in 0..count {
        doc.spawn("Cube")
            .position_vec(Vec3::new(index as f32 * 1.5 - 3.0, 0.0, 0.0))
            .mesh_cube()
            .material(grey())
            .build();
    }
    doc
}

fn renderer(doc: SceneDocument, config: &RenderConfig) -> Option<HeadlessRenderer> {
    match HeadlessRenderer::new(doc, config.clone(), SIZE, SIZE) {
        Ok(renderer) => Some(renderer),
        Err(err) if err.contains("adapter") && std::env::var_os("VIBE_REQUIRE_GPU").is_none() => {
            eprintln!("skipped: {err}");
            None
        }
        Err(err) => panic!("cannot create renderer: {err}"),
    }
}

/// The counts of each of the first frames.
fn frames(doc: SceneDocument, config: &RenderConfig, frames: u32) -> Option<Vec<FrameCounts>> {
    let mut renderer = renderer(doc, config)?;
    let counts = (0..frames)
        .map(|_| {
            renderer.run(1).expect("frame should render");
            renderer.frame_counts()
        })
        .collect();
    Some(counts)
}

/// The counts of a frame after the first ones, when everything that is made once exists.
fn later_frame(doc: SceneDocument, config: &RenderConfig) -> Option<FrameCounts> {
    frames(doc, config, 3)?.pop()
}

/// Shadows, ambient occlusion and bloom, with the settings of the high and medium tiers.
fn shadows_occlusion_and_bloom(config: &mut RenderConfig) {
    with_shadows(config);
    config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
    config.bloom = Bloom::Glow(BloomSettings::default());
}

/// The shadows of the sun and of lamps, of the high tier.
fn with_shadows(config: &mut RenderConfig) {
    config.sun_shadows = SunShadows::of(QualityTier::High);
    config.lamp_shadows = LampShadows::of(QualityTier::High);
}

fn many_features() -> RenderConfig {
    let mut config = RenderConfig::default();
    shadows_occlusion_and_bloom(&mut config);
    config.smoothing = Smoothing::Temporal;
    config
}

/// `cubes`, with a point light and a spot light that cast shadows.
fn cubes_and_lamps() -> SceneDocument {
    let mut doc = cubes(3, true);
    let point = PointLight::new(Vec3::ONE, 12.0).with_shadows(true);
    doc.spawn("Point")
        .position(0.0, 6.0, 0.0)
        .component("PointLight", &point)
        .build();
    let spot = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 12.0, 0.6).with_shadows(true);
    doc.spawn("Spot")
        .position(2.0, 6.0, 0.0)
        .component("SpotLight", &spot)
        .build();
    doc
}

// REQ-RND-013, criterion 1
#[test]
fn a_frame_reports_its_draws_objects_and_uploads() {
    let Some(counts) = frames(cubes(3, true), &many_features(), 3) else {
        return;
    };
    let first = counts[0];
    assert!(first.draw_calls > 0, "{first:?}");
    assert!(
        first.triangles >= 3 * triangles(&PrimitiveType::Cube),
        "{first:?}"
    );
    assert!(first.buffers > 0, "{first:?}");
    assert!(first.textures > 0, "{first:?}");
    assert!(first.bind_groups > 0, "{first:?}");
    assert!(
        first.pipelines > 0,
        "the passes are made in the first frame: {first:?}"
    );
    assert!(first.uploaded_bytes > 0, "{first:?}");
    // Later frames do not make the passes again, and draw the same as each other. The
    // first frame draws the shadow maps of still objects, which are kept.
    assert_eq!(counts[1].pipelines, 0, "{:?}", counts[1]);
    assert_eq!(counts[2], counts[1]);
    assert!(counts[1].draw_calls < first.draw_calls, "{counts:?}");
}

// REQ-RND-013, criterion 3
#[test]
fn the_same_scene_gives_the_same_counts_in_two_runs() {
    let config = many_features();
    let Some(first) = frames(cubes(4, true), &config, 4) else {
        return;
    };
    let second = frames(cubes(4, true), &config, 4).expect("the GPU was there a moment ago");
    assert_eq!(first, second);
}

// REQ-RND-013, criterion 4
#[test]
fn one_more_object_adds_its_triangles_in_every_pass_that_draws_it() {
    let config = RenderConfig::default();
    let cube = triangles(&PrimitiveType::Cube);
    let Some(two) = later_frame(cubes(2, false), &config) else {
        return;
    };
    // Without shadows, only the pass that draws the materials draws a cube. Cubes of one
    // mesh are instances of one draw call.
    let three = later_frame(cubes(3, false), &config).expect("GPU");
    assert_eq!(three.triangles - two.triangles, cube, "{two:?} {three:?}");
    assert_eq!(three.draw_calls, two.draw_calls, "{two:?} {three:?}");

    // Another mesh needs a draw call of its own.
    let mut doc = cubes(2, false);
    doc.spawn("Sphere").mesh_sphere().material(grey()).build();
    let sphere = later_frame(doc, &config).expect("GPU");
    assert_eq!(sphere.draw_calls - two.draw_calls, 1, "{two:?} {sphere:?}");
    assert_eq!(sphere.triangles - two.triangles, triangles(&SPHERE));

    // In the first frame the sun draws its shadow maps, each with one draw call for the
    // cubes. A cube adds its triangles to each of them, and to the pass of the materials.
    let mut shadows = config;
    with_shadows(&mut shadows);
    let plain = frames(cubes(2, false), &shadows, 1).expect("GPU")[0];
    let two = frames(cubes(2, true), &shadows, 1).expect("GPU")[0];
    let three = frames(cubes(3, true), &shadows, 1).expect("GPU")[0];
    let shadow_maps = two.draw_calls - plain.draw_calls;
    assert!(shadow_maps > 0, "{plain:?} {two:?}");
    assert_eq!(three.draw_calls, two.draw_calls, "{two:?} {three:?}");
    assert_eq!(
        three.triangles - two.triangles,
        cube * (1 + shadow_maps),
        "{two:?} {three:?}"
    );
}

// REQ-RND-013, criterion 5
#[test]
fn passes_that_are_switched_off_are_not_counted() {
    let config = RenderConfig::default();
    let Some(off) = later_frame(cubes(3, true), &config) else {
        return;
    };
    // A light that casts shadows changes nothing while shadows are off.
    let no_casting = later_frame(cubes(3, false), &config).expect("GPU");
    assert_eq!(no_casting, off);

    let mut on = config;
    shadows_occlusion_and_bloom(&mut on);
    let on = later_frame(cubes(3, true), &on).expect("GPU");
    assert!(on.draw_calls > off.draw_calls, "{off:?} {on:?}");
    assert!(on.triangles > off.triangles, "{off:?} {on:?}");
}

// REQ-RND-013, criterion 6: what the size of the picture makes counts too.
#[test]
fn a_new_size_counts_towards_the_next_frame() {
    let Some(mut renderer) = renderer(cubes(1, false), &RenderConfig::default()) else {
        return;
    };
    renderer.run(2).expect("frame should render");
    let still = renderer.frame_counts();
    renderer.resize(SIZE * 2, SIZE);
    renderer.run(1).expect("frame should render");
    let resized = renderer.frame_counts();
    assert!(resized.textures > still.textures, "{still:?} {resized:?}");
}

// REQ-RND-035, criterion 3, for the buffers (#382, parts 1 and 2). The parameters of the
// passes, and the data of the view and the scene, are written into buffers that are kept.
#[test]
fn later_frames_make_no_buffers() {
    let mut config = many_features();
    config.exposure = Exposure::Adapting(AutoExposure::default());
    let Some(without_lamps) = later_frame(cubes(3, true), &config) else {
        return;
    };
    let with_lamps = later_frame(cubes_and_lamps(), &config).expect("GPU");
    assert!(
        with_lamps.draw_calls > without_lamps.draw_calls,
        "the lamps draw shadow maps: {without_lamps:?} {with_lamps:?}"
    );
    for moving in [false, true] {
        let mut renderer = renderer(cubes_and_lamps(), &config).expect("GPU");
        renderer.run(1).expect("frame should render");
        for frame in 1..4 {
            if moving {
                let position = Vec3::new(frame as f32 * 0.5, 2.0, 10.0);
                renderer.move_camera(position, Quat::from_rotation_y(frame as f32 * 0.05));
            }
            renderer.run(1).expect("frame should render");
            let counts = renderer.frame_counts();
            assert_eq!(
                counts.buffers, 0,
                "frame {frame}, camera moving: {moving}, {counts:?}"
            );
        }
    }
}

/// Runs one frame and returns how many buffers it made.
fn buffers_of_a_frame(renderer: &mut HeadlessRenderer) -> u64 {
    renderer.run(1).expect("frame should render");
    renderer.frame_counts().buffers
}

// REQ-RND-035, criterion 4, for the buffers (#382, part 1). A new size, a new setting or more
// lamps than before may make buffers in the next frame, but not in the frame after it.
#[test]
fn buffers_are_made_again_only_in_the_frame_after_a_change() {
    let config = many_features();
    let Some(mut renderer) = renderer(cubes_and_lamps(), &config) else {
        return;
    };
    renderer.run(2).expect("frame should render");

    renderer.resize(SIZE * 2, SIZE);
    assert!(buffers_of_a_frame(&mut renderer) > 0, "a new size");
    assert_eq!(buffers_of_a_frame(&mut renderer), 0, "after a new size");

    let mut changed = config;
    if let Bloom::Glow(bloom) = &mut changed.bloom {
        bloom.intensity *= 2.0;
    }
    changed.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
    renderer.set_config(changed);
    buffers_of_a_frame(&mut renderer);
    assert_eq!(buffers_of_a_frame(&mut renderer), 0, "after a new setting");

    // Many more lamps than the buffer of the lamps holds.
    for index in 0..64 {
        let position = Vec3::new(index as f32 * 0.25 - 8.0, 1.0, 0.0);
        let lamp = PointLight::new(Vec3::ONE, 4.0);
        renderer
            .world_mut()
            .spawn((Transform::from_position(position), lamp));
    }
    assert!(buffers_of_a_frame(&mut renderer) > 0, "more lamps");
    assert_eq!(buffers_of_a_frame(&mut renderer), 0, "after more lamps");
}

// Features keep their passes while their settings stay (#384). A setting that a kept pass takes
// as it is, such as the curve of tone mapping, makes no new pipeline; a setting of another
// version, such as bloom, makes the pipelines of that pass only.
#[test]
fn a_new_setting_makes_new_pipelines_only_for_the_pass_it_belongs_to() {
    let config = many_features();
    let Some(mut renderer) = renderer(cubes(3, true), &config) else {
        return;
    };
    renderer.run(2).expect("frame should render");
    let pipelines_after = |renderer: &mut HeadlessRenderer, config: &RenderConfig| {
        renderer.set_config(config.clone());
        renderer.run(1).expect("frame should render");
        renderer.frame_counts().pipelines
    };

    let mut curve = config.clone();
    curve.tonemapping = Tonemapping::AgX;
    assert_eq!(pipelines_after(&mut renderer, &curve), 0, "a new curve");

    let mut bloom = curve;
    if let Bloom::Glow(settings) = &mut bloom.bloom {
        settings.intensity *= 2.0;
    }
    let made = pipelines_after(&mut renderer, &bloom);
    assert!(made > 0, "a new bloom pass");
    let fresh = renderer_counts_of_a_new_frame(&bloom).expect("GPU");
    assert!(
        made < fresh.pipelines,
        "{made} of {} pipelines",
        fresh.pipelines
    );
}

/// The counts of the first frame of a new renderer.
fn renderer_counts_of_a_new_frame(config: &RenderConfig) -> Option<FrameCounts> {
    frames(cubes(3, true), config, 1)?.pop()
}

// REQ-RND-029, criterion 5: a version that is not chosen adds no pass, texture or pipeline.
// A renderer that had shadows, ambient occlusion, bloom, TAA and the adapting exposure, and is
// switched to the default frame, draws exactly what a renderer of the default frame draws.
#[test]
fn versions_that_are_no_longer_chosen_leave_nothing_in_the_frame() {
    let default = RenderConfig::default();
    let Some(alone) = later_frame(cubes(3, true), &default) else {
        return;
    };
    let mut config = many_features();
    config.exposure = Exposure::Adapting(AutoExposure::default());
    let mut renderer = renderer(cubes(3, true), &config).expect("GPU");
    renderer.run(2).expect("frame should render");

    renderer.set_config(default);
    renderer.run(3).expect("frame should render");
    assert_eq!(renderer.frame_counts(), alone);
}
