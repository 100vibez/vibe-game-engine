//! What a scene needs is made while nobody sees it, and nothing is left for the frames that
//! are seen (ADR-0172). Without a GPU the tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

use std::time::{Duration, Instant};

use glam::{Mat4, Vec3};
use vibe_assets::{
    AssetNames, Assets, MeshInModel, MeshPart, Model, ModelMaterial, ModelNode, Sheet, TileGrid,
};
use vibe_core::ecs::World;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{
    Bloom, Camera, FogSettings, IndirectLight, LampShadows, Mesh, Occlusion, OutputSettings,
    PointLight, ProbeVolume, QualityTier, ReflectionProbe, RenderConfig, Smoothing, SunShadows,
    TextInWorld,
};

use super::*;
use crate::asset_loading::Stores;
use crate::render::capture::read_texture;
use crate::render::extraction::{extract_scene_data, LayerToDraw, PictureOfSprites};
use crate::render::state::PictureUse;
use crate::render::{test_gpu, TextureSettings};

const PANE: &str = "pane.gltf";

struct Stage {
    state: RenderState,
    world: World,
    output: wgpu::Texture,
    layers: Vec<LayerToDraw>,
}

impl Stage {
    /// A cube before a camera, drawn once.
    fn new() -> Option<Self> {
        let context = test_gpu::headless(64, 64)?;
        let output = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Shader Making Test Output"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: context.surface_format(),
            usage: context.surface_config.usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let tier = QualityTier::High;
        let config = RenderConfig {
            sun_shadows: SunShadows::of(tier),
            lamp_shadows: LampShadows::of(tier),
            occlusion: Occlusion::ScreenSpace(tier.ssao_settings()),
            indirect_light: IndirectLight::Probes,
            smoothing: Smoothing::Temporal,
            bloom: Bloom::Glow(Default::default()),
            ..Default::default()
        };
        let settings = TextureSettings::default();
        let state = RenderState::from_context(context, config, &settings).expect("state");
        let mut world = World::new();
        let camera = Camera::orthographic(10.0, 0.1, 100.0);
        world.spawn((Transform::from_xyz(0.0, 0.0, 10.0), camera));
        world.spawn((Transform::default(), Mesh::cube()));
        Some(Self {
            state,
            world,
            output,
            layers: Vec::new(),
        })
    }

    fn draw(&mut self, usage: PictureUse) {
        compute_global_transforms(&mut self.world);
        let mut scene = extract_scene_data(&mut self.world, self.state.dimensions());
        if !self.layers.is_empty() {
            scene.sprites.layers = self.layers.clone();
            scene.sprites.pictures.push(PictureOfSprites {
                id: Assets::<Model>::default().add(pane()).id(),
                file: "tiles.png".into(),
            });
        }
        let output = self.output.create_view(&Default::default());
        self.state.use_picture(usage);
        self.state
            .render_graph_frame(&output, &scene, Stores::of(&self.world), 1.0 / 60.0)
            .expect("the frame is drawn");
        // As a game counts them.
        if self.state.frame_index() > 0 || !self.state.waits_for_shaders() {
            self.state.next_frame();
        }
    }

    fn picture(&self) -> image::RgbaImage {
        let context = &self.state.context;
        read_texture(&context.device, &context.queue, &self.output).expect("a picture")
    }

    /// Everything for which a scene needs shaders of its own.
    fn put_everything(&mut self) {
        let world = &mut self.world;
        world.spawn((Transform::default(), ReflectionProbe::default()));
        world.spawn((Transform::default(), ProbeVolume::default()));
        world.spawn((Transform::from_xyz(2.0, 2.0, 2.0), PointLight::default()));
        world.spawn((Transform::default(), TextInWorld::new("Archive")));
        world.insert_resource(FogSettings {
            enabled: true,
            ..Default::default()
        });
        self.put_glass(Vec3::ZERO);
    }

    fn put_glass(&mut self, place: Vec3) {
        let entity = (Transform::from_position(place), Mesh::asset(PANE));
        self.world.spawn(entity);
        // Names the model, so that it can be put into its store.
        extract_scene_data(&mut self.world, (1, 1));
        let names = self.world.resource::<AssetNames>();
        let id = names.find::<Model>(PANE).expect("a handle").id();
        let mut models = Assets::<Model>::default();
        models.insert_with_id(id, pane());
        self.world.insert_resource(models);
    }

    /// Draws unseen frames until nothing is missing. Returns the names of what was, and how
    /// many pipelines the frames made themselves.
    fn prepare(&mut self) -> (HashSet<String>, u64) {
        let (start, mut names, mut made) = (Instant::now(), HashSet::new(), 0);
        loop {
            self.draw(PictureUse::Covered);
            made += self.state.frame_counts().pipelines;
            let missing = self.state.missing(&self.world);
            if missing.copies.is_empty() && missing.shaders.is_empty() {
                return (names, made);
            }
            names.extend(missing.shaders);
            assert!(start.elapsed() < Duration::from_secs(60), "{names:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The pipelines that the next ten frames make, which are seen.
    fn made_when_seen(&mut self) -> Vec<u64> {
        let frame = |_| {
            self.draw(PictureUse::Shown);
            self.state.frame_counts().pipelines
        };
        (0..10).map(frame).collect()
    }
}

/// A model that is one pane of thin glass.
fn pane() -> Model {
    let part = MeshPart {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: None,
        uvs: None,
        second_uvs: None,
        indices: Some(vec![0, 1, 2]),
        material_index: Some(0),
    };
    Model {
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel {
            name: None,
            parts: vec![part],
        }],
        materials: vec![ModelMaterial {
            transmission: 0.5,
            ..Default::default()
        }],
        textures: Vec::new(),
        picture_settings: Default::default(),
        level_sizes: Vec::new(),
        emissive_luminance: 1.0,
    }
}

#[test]
fn req_scene_045_a_scene_makes_no_pipeline_in_its_first_ten_frames() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.draw(PictureUse::Shown);
    stage.draw(PictureUse::Kept);
    stage.put_everything();
    let (names, made) = stage.prepare();
    for name in ["reflection_probes", "thin glass", "fog", "world_text"] {
        assert!(names.contains(name), "{name} is not among {names:?}");
    }
    assert_eq!(made, 0, "a frame waited for a pipeline");
    assert_eq!(stage.made_when_seen(), [0; 10]);
}

#[test]
fn req_scene_045_the_first_scene_of_a_game_is_made_the_same_way() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.put_everything();
    let (names, _) = stage.prepare();
    assert!(names.contains("tonemap"), "every pass is new: {names:?}");
    assert_eq!(stage.made_when_seen(), [0; 10]);
}

#[test]
fn req_scene_045_keeping_the_picture_of_a_scene_makes_no_pipeline() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let (names, _) = stage.prepare();
    assert!(names.contains("kept picture"), "with the others: {names:?}");
    for change in 1..=2 {
        stage.draw(PictureUse::Shown);
        stage.draw(PictureUse::Kept);
        let made = stage.state.frame_counts().pipelines;
        assert_eq!(made, 0, "change {change}");
        let (_, made) = stage.prepare();
        assert_eq!(made, 0, "change {change}, over the new scene");
    }
}

#[test]
fn req_scene_045_glass_that_the_camera_does_not_see_is_foreseen() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.put_glass(Vec3::X * 1000.0);
    let (names, _) = stage.prepare();
    assert!(names.contains("thin glass"), "{names:?}");
}

/// A layer of tiles that is far beside the camera.
fn tiles_beside(world: &mut World) -> LayerToDraw {
    let sheet = "picture = 'tiles.png'\n[grid]\ncell = [16, 16]\ncolumns = 2\nrows = 1\n";
    LayerToDraw {
        entity: world.spawn(()),
        place: Mat4::from_translation(Vec3::X * 1000.0),
        shift: Vec3::ZERO,
        grid: Arc::new(TileGrid::parse("tiles = '''\n0 1\n'''").expect("tiles")),
        sheet: Arc::new(Sheet::parse(sheet).expect("a sheet")),
        changes: Arc::default(),
        tile_size: [1.0; 2],
        color: [1.0; 4],
        picture: 0,
        picture_failed: false,
    }
}

#[test]
fn req_scene_045_tiles_that_the_camera_does_not_see_are_foreseen() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.layers = vec![tiles_beside(&mut stage.world)];
    let (names, _) = stage.prepare();
    assert!(names.contains("tile maps"), "{names:?}");
}

#[test]
fn req_scene_045_what_comes_later_is_made_in_its_frame_and_named_once() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.prepare();
    stage.draw(PictureUse::Shown);
    assert!(!stage.state.making.known.contains("reflection_probes"));
    stage
        .world
        .spawn((Transform::default(), ReflectionProbe::default()));
    stage.draw(PictureUse::Shown);
    assert!(stage.state.frame_counts().pipelines > 0);
    let making = &mut stage.state.making;
    let size = making.size;
    let mut told = |name: &str, size| making.note_seen(vec![name.to_owned()], size, 0.0);
    assert!(told("reflection_probes", size).is_empty(), "twice");
    assert_eq!(told("fire", size), ["fire"]);
}

// REQ-SCENE-045: the log tells of what is made in the midst of play also when the scene had the
// same pass with another shader, or was not prepared unseen, as in a renderer without a window.
#[test]
fn req_scene_045_a_pass_that_is_made_again_in_play_is_named_once() {
    let mut making = ShaderMaking::default();
    let part = || vec!["opaque".to_owned()];
    let (size, other) = ((64, 64), (128, 64));
    assert!(making.note_seen(part(), size, 0.1).is_empty(), "the start");
    assert!(
        making.note_seen(Vec::new(), size, 1.0).is_empty(),
        "nothing"
    );
    assert!(making.note_seen(part(), other, 0.1).is_empty(), "a size");
    assert_eq!(making.note_seen(part(), other, 0.1), ["opaque"]);
    assert!(making.note_seen(part(), other, 0.1).is_empty(), "twice");
    // After another scene was prepared, its start is a start.
    let mut making = ShaderMaking::default();
    assert!(making.note_seen(Vec::new(), size, 5.0).is_empty());
    making.note(&[Unmade::new("opaque", |_| {})]);
    assert!(making.note_seen(part(), size, 0.1).is_empty(), "prepared");
}

#[test]
fn req_scene_045_a_thread_that_fails_leaves_the_work_to_the_frame() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let gpu = (&stage.state.context.device, &stage.state.context.queue);
    let fails = Unmade::new("broken", |_| panic!("the shader does not compile"));
    stage.state.making.start(gpu, vec![fails]);
    let (names, made) = stage.prepare();
    assert!(made > 0, "the frame makes them: {names:?}");
    assert_eq!(stage.made_when_seen(), [0; 10]);
}

#[test]
fn req_scene_045_without_threads_each_frame_makes_one_part() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    stage.state.making.most_threads = 0;
    stage.put_everything();
    let mut before = usize::MAX;
    loop {
        stage.draw(PictureUse::Covered);
        let lacks = stage.state.making.lacks().len();
        if lacks == 0 {
            break;
        }
        // Thin glass, fog and the like show up when their pass is there.
        assert!(lacks <= before, "{lacks} after {before}");
        before = lacks;
        assert!(stage.state.making.threads.is_empty());
    }
    assert_eq!(stage.made_when_seen(), [0; 10]);
}

#[test]
fn req_scene_045_settings_that_change_while_a_pass_is_made_hold() {
    if Stage::new().is_none() {
        return;
    }
    let config = |stops| RenderConfig {
        output: OutputSettings {
            exposure: stops,
            ..Default::default()
        },
        ..Default::default()
    };
    let picture = |first: f32, then: f32| {
        let mut stage = Stage::new().expect("there was one");
        stage.state.update_pipeline_config(config(first));
        stage.state.rebuild_pipeline();
        stage.draw(PictureUse::Covered);
        assert!(stage.state.waits_for_shaders());
        stage.state.update_pipeline_config(config(then));
        stage.state.rebuild_pipeline();
        stage.prepare();
        stage.draw(PictureUse::Shown);
        stage.picture()
    };
    let expected = picture(2.0, 2.0);
    assert!(expected != picture(-2.0, -2.0), "the exposure is seen");
    assert_eq!(picture(-2.0, 2.0), expected, "the old exposure stayed");
}

mod lamp_maps;
mod looks;
