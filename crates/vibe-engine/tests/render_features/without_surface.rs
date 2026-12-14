//! A frame without solid objects and sky, in which a colour reaches the screen as it is stored
//! (REQ-RND-043).

use std::path::PathBuf;

use image::{Rgba, RgbaImage};
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::Transform;
use vibe_engine::ecs::With;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::graph::{RenderPassBuilder, RenderPassExecutionContext};
use vibe_engine::renderer::work::prelude::*;
use vibe_engine::renderer::{
    Added, AutoExposure, Bloom, BloomSettings, DebugVisualization, Exposure, FrameBuilder,
    FrameTargets, FxaaSettings, GameFeature, IndirectLight, KeptPass, LampShadows, Mesh,
    NodeContext, Point, PointLight, QualityTier, Reflections, RenderConfig, RenderFeature,
    Smoothing, SunShadows, Surface, TextInWorld, TextLook, Tonemapping, Transparent, HDR_FORMAT,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;
use crate::gpu_driver;
use crate::scene_renderer::{Caller, SIZE};

/// Draws the pixels of a picture onto the same pixels of the frame.
const PICTURE_SHADER: &str = r"
@group(0) @binding(0) var picture: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(picture, vec2<i32>(at.xy), 0);
}
";

/// What [`Picture`] draws with, made once.
struct PicturePass {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

impl PicturePass {
    fn new((device, queue): (&wgpu::Device, &wgpu::Queue), image: &RgbaImage) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("picture"),
            source: wgpu::ShaderSource::Wgsl(PICTURE_SHADER.into()),
        });
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("picture"),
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
                targets: &[Some(HDR_FORMAT.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let view = stored_texture(device, queue, image).create_view(&Default::default());
        let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("picture"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        Self { pipeline, group }
    }

    fn draw(&self, ctx: &mut NodeContext<'_>, target: &wgpu::TextureView) {
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw_counted(0..3, 0..1);
    }
}

/// A texture with the bytes of a picture file, as the colour textures of materials are.
fn stored_texture(device: &wgpu::Device, queue: &wgpu::Queue, image: &RgbaImage) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width: image.width(),
        height: image.height(),
        depth_or_array_layers: 1,
    };
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(4 * image.width()),
        rows_per_image: None,
    };
    queue.upload_texture(texture.as_image_copy(), image.as_raw(), layout, size);
    texture
}

/// A feature of a game: a picture in front of everything, pixel by pixel.
struct Picture {
    image: RgbaImage,
    passes: KeptPass<PicturePass>,
}

impl Picture {
    /// `config` with the picture in it. A feature belongs to one renderer, so each gets its own.
    fn over(config: &RenderConfig, image: &RgbaImage) -> RenderConfig {
        let feature = GameFeature::new(Self {
            image: image.clone(),
            passes: KeptPass::default(),
        });
        let mut config = config.clone();
        config.added.push(Added {
            point: Point::BeforeToneMapping,
            feature,
        });
        config
    }
}

impl RenderFeature for Picture {
    fn name(&self) -> &'static str {
        "picture"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let hdr = targets.hdr;
        let pass = RenderPassBuilder::new("picture")
            .add_color_attachment(hdr, None)
            .write(hdr);
        let node = self.passes.node(frame.plan(), &());
        let image = self.image.clone();
        let init = move |ctx: &RenderPassExecutionContext<'_>| {
            PicturePass::new((ctx.device, ctx.queue), &image)
        };
        frame.add_pass(pass, targets, node, init, move |pass, ctx, resources| {
            pass.draw(ctx, &*resources.texture(hdr)?);
            Ok(())
        });
    }
}

/// Every value of each channel, as greys and as colours, next to very different ones, so that a
/// pixel that takes a little from its neighbour is found.
pub fn every_value(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let value = ((x / 2 + y * 7) % 256) as u8;
        let [r, g, b] = match (x % 2, y % 2) {
            (0, 0) => [value; 3],
            (1, 0) => [255 - value; 3],
            (0, _) => [value, 255 - value, value ^ 0x5a],
            _ => [255 - value, value ^ 0xa5, value],
        };
        Rgba([r, g, b, 255])
    })
}

/// Panics with the number of pixels that differ, and the first of them.
pub fn assert_same_bytes(shown: &RgbaImage, stored: &RgbaImage, what: &str) {
    assert_eq!(shown.dimensions(), stored.dimensions(), "{what}");
    let pairs = shown.enumerate_pixels().zip(stored.pixels());
    let mut other = pairs.filter(|((_, _, shown), stored)| shown != stored);
    if let Some(((x, y, shown), stored)) = other.next() {
        let count = other.count() + 1;
        panic!("{what}: {count} pixels differ; at ({x}, {y}) {stored:?} is shown as {shown:?}");
    }
}

/// A renderer of an empty scene.
fn empty(config: RenderConfig, width: u32, height: u32) -> Option<HeadlessRenderer> {
    let scene = SceneDocument::new("empty");
    gpu_driver::open(|| HeadlessRenderer::new(scene, config, width, height))
}

// REQ-RND-043, criterion 2
#[test]
fn req_rnd_043_the_background_is_the_colour_that_was_given() {
    let mut renderer = require_gpu!(empty(RenderConfig::for_2d(), 8, 8));
    let greys = (0..=255).map(|value| [value; 3]);
    let colours = (0..=255).map(|value: u8| [value, 255 - value, value ^ 0x5a]);
    for background in greys.chain(colours) {
        renderer.set_config(RenderConfig {
            background,
            ..RenderConfig::for_2d()
        });
        let shown = renderer.render(1).expect("frame should render");
        let [r, g, b] = background;
        let stored = RgbaImage::from_pixel(8, 8, Rgba([r, g, b, 255]));
        assert_same_bytes(&shown, &stored, "the background");
    }
}

// REQ-RND-043, criterion 3
#[test]
fn req_rnd_043_a_picture_reaches_the_screen_with_the_bytes_of_its_file() {
    for (width, height) in [(256, 144), (1921, 1081)] {
        let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("stored_{width}.png"));
        every_value(width, height)
            .save(&file)
            .expect("save the picture");
        let stored = image::open(&file).expect("read the picture").to_rgba8();
        let config = Picture::over(&RenderConfig::for_2d(), &stored);
        let mut renderer = require_gpu!(empty(config, width, height));
        let shown = renderer.render(1).expect("frame should render");
        assert_same_bytes(&shown, &stored, &format!("{width} x {height}"));
    }
}

// REQ-RND-043, criterion 3, for a display whose format does not encode by itself.
#[test]
fn req_rnd_043_the_bytes_are_the_same_on_a_display_without_the_curve() {
    let stored = every_value(SIZE.0, SIZE.1);
    let config = Picture::over(&RenderConfig::for_2d(), &stored);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let caller = Caller::with_format(config, AssetRoot::default(), format);
    let shown = require_gpu!(caller).draw(1);
    assert_same_bytes(&shown, &stored, "a display without the curve of sRGB");
}

/// A camera and a sun, and in front of the camera cubes of solid and of cut-out material, if
/// they are asked for.
fn scene(solid: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_shadows(true));
    let lamp = PointLight::new(Vec3::ONE, 12.0).with_shadows(true);
    scene
        .doc
        .spawn("Lamp")
        .position(0.0, 3.0, 2.0)
        .component("PointLight", &lamp)
        .build();
    if solid {
        let mut cut_out = matte(0.2, 0.9, 0.2);
        cut_out.alpha_cutoff = Some(0.5);
        scene.cube(Vec3::new(-1.0, 0.0, 0.0), Vec3::ONE, matte(0.9, 0.2, 0.2));
        scene.cube(Vec3::new(1.0, 0.0, 0.0), Vec3::ONE, cut_out);
    }
    scene
}

type Change = (&'static str, fn(&mut RenderConfig));

/// What a frame without solid objects can have besides.
const CHOICES: [Change; 12] = [
    ("nothing", |_| ()),
    ("temporal", |c| c.smoothing = Smoothing::Temporal),
    ("fast", |c| {
        c.smoothing = Smoothing::Fast(FxaaSettings::default());
    }),
    ("adapting", |c| {
        c.exposure = Exposure::Adapting(AutoExposure::default());
    }),
    ("glow", |c| c.bloom = Bloom::Glow(BloomSettings::default())),
    ("curve", |c| c.tonemapping = Tonemapping::AgX),
    ("half the size", |c| c.output.scale = 0.5),
    ("transparent", |c| {
        c.transparent = Transparent::SortedBlended;
    }),
    ("depth", |c| c.debug.mode = Some(DebugVisualization::Depth)),
    ("pyramid", |c| c.debug.mode = Some(DebugVisualization::HiZ)),
    ("pyramid, temporal", |c| {
        c.smoothing = Smoothing::Temporal;
        c.debug.mode = Some(DebugVisualization::HiZ);
    }),
    ("overdraw", |c| {
        c.debug.mode = Some(DebugVisualization::Overdraw);
    }),
];

/// Some frames of a scene in which the cubes move, if there are any.
fn moving(solid: bool, config: &RenderConfig) -> Option<RgbaImage> {
    let mut renderer = scene(solid).renderer(config)?;
    for _ in 0..4 {
        renderer.run(1).expect("frame should render");
        let world = renderer.world_mut();
        let mut cubes = world.query_filtered::<&mut Transform, With<Mesh>>();
        for mut transform in cubes.iter_mut(world) {
            transform.position.x += 0.1;
        }
    }
    Some(renderer.render(1).expect("frame should render"))
}

// REQ-RND-043, criterion 4
#[test]
fn req_rnd_043_solid_objects_leave_no_trace_in_the_picture() {
    let stored = every_value(WIDTH, HEIGHT);
    for (name, choose) in CHOICES {
        let mut config = RenderConfig::for_2d();
        config.background = [40, 80, 120];
        choose(&mut config);
        let picture = |solid| moving(solid, &Picture::over(&config, &stored));
        let with = require_gpu!(picture(true));
        let without = picture(false).expect("GPU");
        assert!(
            with == without,
            "{name}: a solid object changed the picture"
        );
    }
}

// REQ-RND-043, criterion 5: everything that lights transparent objects can be chosen, and lights
// them over the background.
#[test]
fn req_rnd_043_transparent_objects_are_lit_over_the_background() {
    let lights: [Change; 5] = [
        ("no shadows", |_| ()),
        ("sun", |c| c.sun_shadows = SunShadows::of(QualityTier::Low)),
        ("lamps", |c| {
            c.lamp_shadows = LampShadows::of(QualityTier::Low);
        }),
        ("probes", |c| c.indirect_light = IndirectLight::Probes),
        ("cascades", |c| {
            c.sun_shadows = SunShadows::of(QualityTier::Low);
            c.debug.mode = Some(DebugVisualization::ShadowCascades);
        }),
    ];
    let mut scene = scene(false);
    let mut glass = matte(0.9, 0.1, 0.1);
    glass.base_color.w = 0.5;
    scene.cube(Vec3::ZERO, Vec3::ONE, glass);
    for (name, choose) in lights {
        let mut config = RenderConfig::for_2d();
        config.background = [0, 0, 200];
        config.transparent = Transparent::SortedBlended;
        choose(&mut config);
        let shot = require_gpu!(scene.shoot(&format!("without_surface_{name}"), &config, 2));
        if config.debug.mode.is_some() {
            continue;
        }
        let (glass, beside) = (shot.color(Vec3::ZERO), shot.color_at(5, 5));
        assert!(glass.x > 0.1 && glass.z > 0.1, "{name}: glass {glass}");
        assert!(beside.x == 0.0 && beside.z > 0.7, "{name}: beside {beside}");
    }
}

// REQ-RND-043, criterion 5
#[test]
fn req_rnd_043_a_refused_setting_is_named_and_changes_nothing() {
    let mut refused = RenderConfig::for_2d();
    refused.reflections = Reflections::ScreenSpace(QualityTier::Low.ssr_settings());
    let mut allowed = RenderConfig::for_2d();
    allowed.background = [10, 200, 30];
    let mut renderer = require_gpu!(empty(allowed, 8, 8));
    let before = renderer.render(1).expect("frame should render");

    let error = HeadlessRenderer::new(SceneDocument::new("empty"), refused.clone(), 8, 8);
    let error = error.err().expect("it is refused at the start");
    assert!(error.contains("`reflections`"), "{error}");

    renderer.set_config(refused);
    let after = renderer.render(2).expect("frame should render");
    assert!(before == after, "the frame before goes on");
}

// REQ-RND-043, criterion 6
#[test]
fn req_rnd_043_the_frame_makes_and_draws_little_and_no_sky() {
    let first_frame = |config: RenderConfig| {
        let mut renderer = empty(config, 64, 64)?;
        renderer.run(1).expect("frame should render");
        Some((renderer.frame_counts(), renderer))
    };
    let (flat, mut renderer) = require_gpu!(first_frame(RenderConfig::for_2d()));
    let (default, _) = first_frame(RenderConfig::default()).expect("GPU");
    // Tone mapping is all that is drawn, with one triangle.
    assert_eq!((flat.draw_calls, flat.triangles), (1, 1), "{flat:?}");
    assert_eq!(flat.pipelines, 1, "{flat:?}");
    assert!(flat.textures < default.textures, "{flat:?} {default:?}");

    renderer.run(1).expect("frame should render");
    let later = renderer.frame_counts();
    let made = [
        later.buffers,
        later.textures,
        later.bind_groups,
        later.pipelines,
    ];
    assert_eq!(made, [0; 4], "a later frame makes nothing: {later:?}");

    // The default renderer draws its sky in its first frame. This one makes every pipeline of
    // that frame now but the one of tone mapping, which it had, so it had no sky.
    renderer.set_config(RenderConfig::default());
    renderer.run(1).expect("frame should render");
    let with_sky = renderer.frame_counts();
    assert_eq!(
        with_sky.pipelines + flat.pipelines,
        default.pipelines,
        "{with_sky:?} {default:?}"
    );
}

// REQ-RND-043, criterion 7
#[test]
fn req_rnd_043_the_surface_can_be_changed_while_the_game_runs() {
    let mut flat = RenderConfig::for_2d();
    flat.background = [200, 100, 50];
    let full = RenderConfig::default();
    let mut scene = scene(true);
    scene.sky();
    let fresh = |config| {
        let mut renderer = scene.renderer(config)?;
        Some(renderer.render(1).expect("frame should render"))
    };
    let (fresh_flat, fresh_full) = (require_gpu!(fresh(&flat)), fresh(&full).expect("GPU"));
    let mut renderer = scene.renderer(&full).expect("GPU");
    for round in 0..2 {
        for (config, expected) in [(&flat, &fresh_flat), (&full, &fresh_full)] {
            renderer.set_config(config.clone());
            let shown = renderer.render(1).expect("frame should render");
            assert!(shown == *expected, "round {round}: {:?}", config.surface);
        }
    }
}

// REQ-RND-043, criterion 6: the first text brings the sky, which lights it, in the same frame.
#[test]
fn req_rnd_043_a_text_in_the_world_is_drawn_over_the_background() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light());
    let mut config = RenderConfig::for_2d();
    config.background = [0, 0, 90];
    for smoothing in [Smoothing::None, Smoothing::Temporal] {
        config.smoothing = smoothing;
        let mut renderer = require_gpu!(scene.renderer(&config));
        let empty = renderer.render(2).expect("frame should render");
        let sign = TextInWorld::new("Sign").with_look(TextLook::new(1.0));
        renderer.world_mut().spawn((sign, Transform::default()));
        let shown = renderer.render(1).expect("frame should render");
        let pairs = shown.pixels().zip(empty.pixels());
        let changed = pairs.filter(|(shown, empty)| shown != empty).count();
        assert!(changed > 100, "{smoothing:?}: {changed} pixels of the text");
    }
}

// A surface that is chosen does not show the background.
#[test]
fn req_rnd_043_the_background_is_not_in_a_frame_with_a_sky() {
    let shoot = |surface, background| {
        let config = RenderConfig {
            surface,
            background,
            ..Default::default()
        };
        let mut renderer = empty(config, 64, 64)?;
        Some(renderer.render(1).expect("frame should render"))
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        let black = require_gpu!(shoot(surface, [0; 3]));
        let red = shoot(surface, [255, 0, 0]).expect("GPU");
        assert!(black == red, "{surface:?}");
    }
}
