//! A game adds its own part of the picture, and its own version of a slot, through the
//! interface that the engine's features use (REQ-RND-030).
//!
//! The features here are what a game would write. The file uses the public interface of the
//! engine only, which is how criterion 6 is checked.

use std::sync::{Arc, Weak};

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::graph::{RenderPassBuilder, TextureDesc};
use vibe_engine::renderer::work::prelude::*;
use vibe_engine::renderer::{
    Added, AmbientLight, FrameBuilder, FrameTargets, FxaaSettings, GameFeature, KeptPass,
    NodeContext, Occlusion, PassGpu, Point, Reads, RenderConfig, RenderFeature, SceneFilm,
    Smoothing,
};

use crate::common::*;

/// Multiplies the colour of the surfaces that face up by `TINT`, which is put before it.
const TINT_SHADER: &str = r"
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(at.xy);
    let colour = textureLoad(picture, pixel, 0);
    // A surface is nearer than the far plane. It faces up when its normal does, in the space
    // of the view of a camera that looks down a little.
    let surface = textureLoad(depth, pixel, 0) < 1.0;
    let up = textureLoad(normals, pixel, 0).y > 0.5;
    return vec4<f32>(select(colour.rgb, colour.rgb * TINT, surface && up), colour.a);
}
";

/// The pass of [`Tint`]: its pipeline, made once.
struct TintPass {
    pipeline: wgpu::RenderPipeline,
}

impl TintPass {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, tint: Vec3) -> Self {
        let source = format!(
            "const TINT = vec3<f32>({:?}, {:?}, {:?});\n{TINT_SHADER}",
            tint.x, tint.y, tint.z
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tint"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tint"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline }
    }

    fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        inputs: [&wgpu::TextureView; 3],
        target: &wgpu::TextureView,
    ) {
        let entries: Vec<_> = (0..)
            .zip(inputs)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        let group = ctx.device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tint"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = begin(ctx, target, wgpu::Color::BLACK);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw_counted(0..3, 0..1);
    }
}

/// A render pass that clears `target` to `color` and draws into it.
fn begin<'a>(
    ctx: &'a mut NodeContext<'_>,
    target: &'a wgpu::TextureView,
    color: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("game"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(color),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// An effect of the game: the surfaces that face up take a colour. It draws a new picture from
/// the old one, with the depth and the normals, and puts it in the place of the old one.
struct Tint {
    name: &'static str,
    point: Point,
    tint: Vec3,
    passes: KeptPass<TintPass>,
    /// Gone when the engine and the game have let the feature go.
    alive: Arc<()>,
}

impl Tint {
    fn new(name: &'static str, point: Point, tint: Vec3) -> Self {
        Self {
            name,
            point,
            tint,
            passes: KeptPass::default(),
            alive: Arc::new(()),
        }
    }
}

impl RenderFeature for Tint {
    fn name(&self) -> &'static str {
        self.name
    }

    fn reads(&self) -> Reads {
        Reads {
            normals: true,
            tone_mapped: self.point == Point::AfterToneMapping,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let Some(normals) = frame.need(self.name, "normals", targets.normals) else {
            return;
        };
        let after_tone_mapping = self.point == Point::AfterToneMapping;
        let (picture, desc) = if after_tone_mapping {
            let ldr = frame.need(self.name, "the tone mapped picture", targets.ldr_output);
            let Some(ldr) = ldr else {
                return;
            };
            (ldr, frame.tone_mapped_desc())
        } else {
            (targets.hdr, frame.picture_desc())
        };
        let (format, tint, depth) = (desc.format, self.tint, targets.depth);
        let tinted = frame.create_texture(self.name, desc);
        let pass = RenderPassBuilder::new(self.name)
            .read_many([picture, depth, normals])
            .add_color_attachment(tinted, None)
            .write(tinted);
        let node = self.passes.node(frame.plan(), &());
        let init = move |gpu: PassGpu<'_>| TintPass::new(gpu.device, format, tint);
        frame.add_pass(pass, targets, node, init, move |pass, ctx, resources| {
            let [picture, depth, normals] = [picture, depth, normals].map(|h| resources.texture(h));
            let target = resources.texture(tinted)?;
            let (picture, depth, normals) = (picture?, depth?, normals?);
            pass.draw(ctx, [&*picture, &*depth, &*normals], &target);
            Ok(())
        });
        if after_tone_mapping {
            targets.ldr_output = Some(tinted);
        } else {
            targets.replace_picture(tinted);
        }
    }
}

/// A version of ambient occlusion of the game: every pixel is half open.
#[derive(Default)]
struct HalfOpen {
    passes: KeptPass<()>,
}

impl RenderFeature for HalfOpen {
    fn name(&self) -> &'static str {
        "half open"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let plan = frame.plan();
        let desc = TextureDesc::new_2d(plan.width, plan.height, wgpu::TextureFormat::R16Float);
        let occlusion = frame.create_texture("half open", desc);
        let pass = RenderPassBuilder::new("half_open")
            .add_color_attachment(occlusion, None)
            .write(occlusion);
        let node = self.passes.node(plan, &());
        frame.add_pass(
            pass,
            targets,
            node,
            |_| (),
            move |(), ctx, resources| {
                let half = wgpu::Color {
                    r: 0.5,
                    g: 0.5,
                    b: 0.5,
                    a: 1.0,
                };
                begin(ctx, &*resources.texture(occlusion)?, half);
                Ok(())
            },
        );
        targets.occlusion = Some(occlusion);
    }
}

/// A floor in the sun, and a box on it. The camera looks down at them.
fn floor_and_box() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 4.0), Vec3::ZERO);
    scene.sun(sun_light());
    scene.cube(Vec3::new(0.0, 0.5, 0.0), Vec3::ONE, matte(0.5, 0.5, 0.5));
    scene
}

/// A point of the floor, and one of the side of the box that faces the camera.
const FLOOR: Vec3 = Vec3::new(-1.5, 0.0, 1.0);
const SIDE: Vec3 = Vec3::new(0.0, 0.4, 0.5);

/// The configuration of `base` with `features` added at their points.
fn with_added(base: &RenderConfig, features: &[(Point, &GameFeature)]) -> RenderConfig {
    let added = features.iter().map(|(point, feature)| Added {
        point: *point,
        feature: (*feature).clone(),
    });
    RenderConfig {
        added: added.collect(),
        ..base.clone()
    }
}

/// The floor took the colour of the tint, and nothing else changed.
fn assert_tinted(without: &Shot, with: &Shot, what: &str) {
    let (before, after) = (without.color(FLOOR), with.color(FLOOR));
    assert!(before.y > 0.1, "{what}: the floor is lit: {before}");
    assert!(
        after.y < 0.6 * before.y,
        "{what}: green on the floor {before} -> {after}"
    );
    assert!(
        (after.x - before.x).abs() < 2.0 / 255.0,
        "{what}: red on the floor {before} -> {after}"
    );
    let side = (with.color(SIDE) - without.color(SIDE)).abs().max_element();
    assert!(
        side < 2.0 / 255.0,
        "{what}: the side of the box changed by {side}"
    );
}

// REQ-RND-030, criteria 1, 2 and 4
#[test]
fn a_feature_of_the_game_changes_the_picture_at_each_point() {
    let scene = floor_and_box();
    let fast = RenderConfig {
        smoothing: Smoothing::Fast(FxaaSettings::default()),
        ..Default::default()
    };
    let cases = [
        (Point::AfterSolid, RenderConfig::default()),
        (Point::BeforeToneMapping, RenderConfig::default()),
        (Point::AfterToneMapping, RenderConfig::default()),
        // Fast smoothing reads the new picture, and nothing else takes it to the display.
        (Point::AfterToneMapping, fast),
    ];
    for (index, (point, base)) in cases.into_iter().enumerate() {
        let without = require_gpu!(scene.shoot(&format!("game_point_{index}_off"), &base, 1));
        let tint = GameFeature::new(Tint::new("tint", point, Vec3::new(1.0, 0.2, 0.2)));
        let config = with_added(&base, &[(point, &tint)]);
        let with = scene.shoot(&format!("game_point_{index}_on"), &config, 1);
        assert_tinted(
            &without,
            &with.expect("GPU"),
            &format!("{point:?}, {:?}", base.smoothing),
        );
    }
}

// REQ-RND-108, criterion 8, and REQ-RND-101, criterion 10: a feature after tone mapping reads
// and writes light. The grain and the noise of the display's steps come after it, and the
// picture is rounded once.
#[test]
fn a_feature_after_tone_mapping_leaves_the_noise_and_the_grain_as_they_are() {
    // The wall faces the camera, so the tint of what faces up changes no pixel of it.
    let point = Point::AfterToneMapping;
    for grain in [0.0, 0.25] {
        let film = SceneFilm {
            grain,
            ..SceneFilm::default()
        };
        let picture = |config: &RenderConfig| {
            let mut renderer = crate::scene_film::wall(20.3).renderer(config)?;
            renderer.world_mut().insert_resource(film);
            Some(renderer.render(3).expect("frame should render"))
        };
        let base = crate::scene_film::plain();
        let own = require_gpu!(picture(&base));
        let tint = GameFeature::new(Tint::new("tint", point, Vec3::new(1.0, 0.2, 0.2)));
        let with = picture(&with_added(&base, &[(point, &tint)])).expect("GPU");
        let moved = own.pixels().zip(with.pixels()).filter(|(a, b)| a != b);
        let pixels = (own.width() * own.height()) as usize;
        let moved = moved.count();
        println!("grain {grain}: {moved} of {pixels} pixels differ");
        assert!(moved * 100 <= pixels, "grain {grain}: {moved} of {pixels}");
        let levels: std::collections::HashSet<u8> = with.pixels().map(|pixel| pixel[1]).collect();
        assert!(levels.len() > 1, "grain {grain}: the wall has the noise");
    }
}

// REQ-RND-030, criterion 1
#[test]
fn features_at_one_point_follow_each_other() {
    let scene = floor_and_box();
    let base = RenderConfig::default();
    let point = Point::BeforeToneMapping;
    let half = |name| GameFeature::new(Tint::new(name, point, Vec3::new(1.0, 0.5, 0.5)));
    // A feature keeps what it made for one renderer, so each renderer has its own.
    let once = with_added(&base, &[(point, &half("first"))]);
    let once = require_gpu!(scene.shoot("game_once", &once, 1));
    let both = with_added(&base, &[(point, &half("first")), (point, &half("second"))]);
    let twice = scene.shoot("game_twice", &both, 1).expect("GPU");
    let (once, twice) = (once.color(FLOOR).y, twice.color(FLOOR).y);
    assert!(
        twice < 0.85 * once,
        "the second reads what the first drew: {once} -> {twice}"
    );
}

/// The light of the floor and of the box, from a sky that is the same everywhere and no other
/// light, with `occlusion`.
fn light_from_around(scene: &TestScene, occlusion: Occlusion) -> Option<[f32; 2]> {
    let mut config = RenderConfig {
        occlusion,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let image = renderer.render_hdr(1).expect("frame should render");
    Some([FLOOR, SIDE].map(|point| {
        let (x, y) = scene.pixel(point, WIDTH, HEIGHT);
        image.get_pixel(x, y).0[1]
    }))
}

// REQ-RND-030, criterion 3
#[test]
fn a_version_of_ambient_occlusion_from_the_game_fills_the_slot() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 4.0), Vec3::ZERO);
    scene.cube(Vec3::new(0.0, 0.5, 0.0), Vec3::ONE, matte(0.5, 0.5, 0.5));
    // Without any light, the engine adds one of its own.
    scene.sun(sun_light().with_intensity(0.0));
    let open = require_gpu!(light_from_around(&scene, Occlusion::None));
    let game = Occlusion::Custom(GameFeature::new(HalfOpen::default()));
    let half = light_from_around(&scene, game).expect("GPU");
    for (open, half) in open.into_iter().zip(half) {
        // Light from around is all the light here, so half of it is left.
        assert!(open > 0.01, "the sky lights the scene: {open}");
        assert!(
            (half / open - 0.5).abs() < 0.002,
            "{half} of {open} is left"
        );
    }
}

/// The renderer after `frames` frames of `config`.
fn after(renderer: &mut HeadlessRenderer, frames: u32) -> image::RgbaImage {
    renderer.render(frames).expect("frame should render")
}

// REQ-RND-030, criterion 5
#[test]
fn a_feature_taken_out_of_the_configuration_leaves_nothing_behind() {
    let scene = floor_and_box();
    let base = RenderConfig::default();
    let point = Point::BeforeToneMapping;
    let tint = Tint::new("tint", point, Vec3::new(1.0, 0.2, 0.2));
    let alive: Weak<()> = Arc::downgrade(&tint.alive);
    let config = with_added(&base, &[(point, &GameFeature::new(tint))]);

    let Some(mut never) = scene.renderer(&base) else {
        return;
    };
    let never_had = after(&mut never, 4);
    let never_counts = never.frame_counts();
    let mut had = scene.renderer(&config).expect("GPU");
    after(&mut had, 2);
    assert!(
        had.frame_counts().draw_calls > never_counts.draw_calls,
        "its pass is counted"
    );
    drop(config);
    had.set_config(scene.with_light(&base));
    let picture = after(&mut had, 2);

    assert_eq!(
        had.frame_counts(),
        never_counts,
        "the counts of a frame without it"
    );
    assert!(picture == never_had, "the picture of a frame without it");
    assert!(alive.upgrade().is_none(), "the engine let the feature go");
}
