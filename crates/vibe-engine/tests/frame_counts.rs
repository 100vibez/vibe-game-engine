//! The renderer counts its work in every frame (REQ-RND-013).
//!
//! The scenes are drawn offscreen and only the counts are compared; no picture is read.
//! Without a GPU adapter the tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

use vibe_engine::core::Transform;
use vibe_engine::ecs::With;
use vibe_engine::math::{Quat, Vec3, Vec4};
use vibe_engine::render::{DebugOverlay, HeadlessRenderer};
use vibe_engine::renderer::mesh::PrimitiveType;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{
    AutoExposure, Bloom, BloomSettings, ContactShadowSettings, ContactShadows, DebugVisualization,
    DirectionalLight, Exposure, FxaaSettings, IndirectLight, LampShadows, Material, Mesh, MeshData,
    Occlusion, PointLight, QualityTier, Reflections, RenderConfig, Smoothing, SpotLight, Sprite,
    SunShadows, Surface, TextInWorld, TextLook, Tonemapping,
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
    gpu_driver::open(|| HeadlessRenderer::new(doc, config.clone(), SIZE, SIZE))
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

/// Frames with every version of every slot at least once.
fn frames_of_all_features() -> Vec<(&'static str, RenderConfig)> {
    let mut all = many_features();
    all.exposure = Exposure::Adapting(AutoExposure::default());
    all.indirect_light = IndirectLight::Probes;
    all.contact_shadows = ContactShadows::ScreenSpace(ContactShadowSettings::default());
    all.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
    let mut forward = all.clone();
    forward.surface = Surface::Forward;
    forward.smoothing = Smoothing::Fast(FxaaSettings::default());
    let mut half = all.clone();
    half.output.scale = 0.5;
    half.smoothing = Smoothing::None;
    let mut frames = vec![
        ("default", RenderConfig::default()),
        ("all", all.clone()),
        ("forward, FXAA", forward),
        ("half the size", half),
    ];
    let views = [
        ("depth", DebugVisualization::Depth),
        ("HiZ", DebugVisualization::HiZ),
        ("cascades", DebugVisualization::ShadowCascades),
        ("shadow atlas", DebugVisualization::ShadowAtlas),
        ("overdraw", DebugVisualization::Overdraw),
        ("unlit", DebugVisualization::Unlit),
        ("wireframe", DebugVisualization::Wireframe),
    ];
    for (name, view) in views {
        let mut debug = all.clone();
        debug.debug.mode = Some(view);
        frames.push((name, debug));
    }
    frames
}

/// Cubes, lamps, glass and two world texts. One is drawn only in front of the camera
/// because it has the same size at every distance.
fn cubes_lamps_glass_texts_and_a_sprite() -> SceneDocument {
    let mut doc = cubes_and_lamps();
    let glass = Material {
        base_color: Vec4::new(0.2, 0.8, 0.3, 0.4),
        ..grey()
    };
    doc.spawn("Glass")
        .position(0.0, 0.5, 2.0)
        .mesh_cube()
        .material(glass)
        .build();
    let sign = TextInWorld::new("Glass").with_look(TextLook::new(0.5));
    doc.spawn("Sign")
        .position(0.0, 1.5, 2.0)
        .component("TextInWorld", &sign)
        .build();
    let name = TextInWorld::new("Lamp").facing_camera().sized_on_screen();
    doc.spawn("Name")
        .position(0.0, 3.0, 0.0)
        .component("TextInWorld", &name.shining(1.0))
        .build();
    doc.spawn("Picture")
        .position(1.0, 1.0, 2.0)
        .component("Sprite", &Sprite::default())
        .build();
    doc
}

/// Runs one frame and returns how many buffers, textures, bind groups and pipelines it made.
fn made_in_a_frame(renderer: &mut HeadlessRenderer) -> [u64; 4] {
    renderer.run(1).expect("frame should render");
    let counts = renderer.frame_counts();
    [
        counts.buffers,
        counts.textures,
        counts.bind_groups,
        counts.pipelines,
    ]
}

const NOTHING: [u64; 4] = [0; 4];

// REQ-RND-035, criterion 3: what the passes need is made in the first frame and kept. The
// camera sees nothing in the first frame. It turns to the cubes, the glass, the texts and the
// sprite, stands still, and then the cubes move.
#[test]
fn later_frames_make_no_gpu_objects() {
    for (name, config) in frames_of_all_features() {
        let Some(mut renderer) = renderer(cubes_lamps_glass_texts_and_a_sprite(), &config) else {
            return;
        };
        let away = std::f32::consts::PI;
        let place = |frame: u32| Vec3::new(frame as f32 * 0.5, 2.0, 10.0);
        renderer.move_camera(place(0), Quat::from_rotation_y(away));
        assert_ne!(made_in_a_frame(&mut renderer), NOTHING, "{name}");
        for frame in 1..=4 {
            let angle = away * (1.0 - frame as f32 / 4.0);
            renderer.move_camera(place(frame), Quat::from_rotation_y(angle));
            let made = made_in_a_frame(&mut renderer);
            assert_eq!(made, NOTHING, "{name}, the camera turns, frame {frame}");
        }
        for frame in 5..=8 {
            let made = made_in_a_frame(&mut renderer);
            assert_eq!(made, NOTHING, "{name}, nothing moves, frame {frame}");
        }
        for frame in 9..=12 {
            let world = renderer.world_mut();
            let mut cubes = world.query_filtered::<&mut Transform, With<Mesh>>();
            for mut transform in cubes.iter_mut(world) {
                transform.position.y += 0.1;
            }
            let made = made_in_a_frame(&mut renderer);
            assert_eq!(made, NOTHING, "{name}, the cubes move, frame {frame}");
        }
    }
}

// REQ-RND-035, criterion 3: with more lamps than shadow maps, the place of the camera decides
// which lamps cast shadows, and how many maps they use.
#[test]
fn a_camera_that_moves_to_other_lamps_makes_no_shadow_maps() {
    let mut doc = cubes(3, true);
    // Near the spot light: it and three point lights, 19 maps. Far from it: four point lights, 24.
    for index in 0..4 {
        let lamp = PointLight::new(Vec3::ONE, 12.0).with_shadows(true);
        doc.spawn("Point")
            .position(index as f32, 3.0, 0.0)
            .component("PointLight", &lamp)
            .build();
    }
    let spot = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 12.0, 0.6).with_shadows(true);
    doc.spawn("Spot")
        .position(0.0, 3.0, 20.0)
        .component("SpotLight", &spot)
        .build();
    let Some(mut renderer) = renderer(doc, &many_features()) else {
        return;
    };
    renderer.move_camera(Vec3::new(0.0, 2.0, 20.0), Quat::IDENTITY);
    assert_ne!(made_in_a_frame(&mut renderer), NOTHING);
    renderer.move_camera(Vec3::new(0.0, 2.0, 5.0), Quat::IDENTITY);
    assert_eq!(made_in_a_frame(&mut renderer), NOTHING, "other lamps");
}

// REQ-RND-035, criterion 4: a new size, a new setting or more lamps than before may make
// objects in the next frame, but not in the frame after it. `KeptBindGroups` has a test that
// what is no longer used is dropped.
#[test]
fn gpu_objects_are_made_again_only_in_the_frame_after_a_change() {
    let config = many_features();
    let Some(mut renderer) = renderer(cubes_and_lamps(), &config) else {
        return;
    };
    renderer.run(2).expect("frame should render");

    for (width, height) in [(SIZE * 2, SIZE), (SIZE, SIZE), (SIZE * 2, SIZE)] {
        renderer.resize(width, height);
        assert_ne!(made_in_a_frame(&mut renderer), NOTHING, "a new size");
        assert_eq!(made_in_a_frame(&mut renderer), NOTHING, "after a new size");
    }

    for (name, config) in frames_of_all_features() {
        renderer.set_config(config);
        assert_ne!(made_in_a_frame(&mut renderer), NOTHING, "{name}");
        assert_eq!(made_in_a_frame(&mut renderer), NOTHING, "after {name}");
    }

    // Many more lamps than the buffer of the lamps holds.
    for index in 0..64 {
        let position = Vec3::new(index as f32 * 0.25 - 8.0, 1.0, 0.0);
        let lamp = PointLight::new(Vec3::ONE, 4.0);
        renderer
            .world_mut()
            .spawn((Transform::from_position(position), lamp));
    }
    assert_ne!(made_in_a_frame(&mut renderer), NOTHING, "more lamps");
    assert_eq!(made_in_a_frame(&mut renderer), NOTHING, "after more lamps");
}

// Features keep their passes while their settings stay (#384). A setting that a kept pass takes
// as it is, such as the curve of tone mapping or the strength and the width of bloom, makes no
// new pipeline; another version, such as fast smoothing, makes the pipelines of that pass only.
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

    let mut kept = config.clone();
    kept.tonemapping = Tonemapping::AgX;
    assert_eq!(pipelines_after(&mut renderer, &kept), 0, "a new curve");
    if let Bloom::Glow(settings) = &mut kept.bloom {
        settings.strength *= 2.0;
        settings.width *= 2.0;
    }
    assert_eq!(pipelines_after(&mut renderer, &kept), 0, "another bloom");

    let mut smoothed = kept;
    smoothed.smoothing = Smoothing::Fast(FxaaSettings::default());
    let made = pipelines_after(&mut renderer, &smoothed);
    assert!(made > 0, "a new pass for smoothing");
    let fresh = renderer_counts_of_a_new_frame(&smoothed).expect("GPU");
    let fresh = fresh.pipelines;
    assert!(made < fresh, "{made} of {fresh} pipelines");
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

// REQ-RND-013, criterion 6, and REQ-TEXT-004, criteria 1 and 2
#[test]
fn req_text_004_the_counts_of_a_frame_have_the_work_of_the_overlay() {
    let Some(mut renderer) = renderer(cubes(3, true), &RenderConfig::default()) else {
        return;
    };
    let mut frame = |lines: &[&str]| {
        let mut overlay = DebugOverlay::new();
        for line in lines {
            overlay.add_line(*line);
        }
        renderer.world_mut().insert_resource(overlay);
        renderer.run(1).expect("frame should render");
        renderer.frame_counts()
    };
    frame(&[]);
    let without = frame(&[]);
    let first = frame(&["FPS 60", "16.7 ms"]);
    assert_eq!(first.draw_calls, without.draw_calls + 1);
    // Two triangles for each character that is not a space.
    assert_eq!(first.triangles, without.triangles + 2 * 11);
    assert!(first.buffers > without.buffers, "{first:?}");

    let second = frame(&["FPS 60", "16.7 ms"]);
    let places = second.uploaded_bytes - without.uploaded_bytes;
    let expected = FrameCounts {
        draw_calls: without.draw_calls + 1,
        triangles: without.triangles + 2 * 11,
        uploaded_bytes: without.uploaded_bytes + places,
        ..without
    };
    assert_eq!(second, expected, "the same lines make nothing");
    assert!(places > 0 && second.uploaded_bytes < first.uploaded_bytes);

    // Only the glyph that is new is drawn into the atlas.
    let changed = frame(&["FPS 69", "16.7 ms"]);
    assert_eq!(changed.buffers, 0, "{changed:?}");
    let glyph = changed.uploaded_bytes - second.uploaded_bytes;
    assert!(glyph > 0, "{changed:?}");
    assert!(glyph < first.uploaded_bytes - second.uploaded_bytes);
    assert_eq!(frame(&[]), without, "without lines it costs nothing");
}
