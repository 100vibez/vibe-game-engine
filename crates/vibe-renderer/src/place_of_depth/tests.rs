use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{DMat4, DVec2, DVec4, Vec2, Vec3};

use super::*;
use crate::pbr::CameraUniformPbr;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// The picture of the cameras, in pixels.
const SIZE: Vec2 = Vec2::new(1920.0, 1080.0);
/// How many places within a pixel temporal smoothing looks through.
const SAMPLES: u32 = 16;
/// How far away the farthest thing is, in metres.
const AWAY: f32 = 120.0;

/// Draws each of the given places into a depth, and gives the way from the camera to what that depth
/// shows: in the first half of the list with the functions of the engine, and in the second with the
/// whole matrix of the camera and its inverse, as it was before issue #1769.
const ASK: &str = "
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    exposure: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(1) var<storage, read_write> places: array<vec4<f32>>;

@compute @workgroup_size(1)
fn ask(@builtin(global_invocation_id) id: vec3<u32>) {
    let place = places[id.x].xyz;
    let eye = camera.camera_position.xyz;
    let clip = clip_of_place(camera.projection, camera.view, eye, place);
    let drawn = clip.xyz / clip.w;
    places[id.x] = vec4<f32>(way_to_depth(drawn.xy, drawn.z), 1.0);
    let whole = camera.view_proj * vec4<f32>(place, 1.0);
    let back = camera.inverse_view_proj * vec4<f32>(whole.xyz / whole.w, 1.0);
    places[id.x + arrayLength(&places) / 2u] = vec4<f32>(back.xyz / back.w - eye, 1.0);
}
";

/// A lens with the picture moved by a part of a pixel, as temporal smoothing moves it.
fn lenses() -> Vec<Mat4> {
    let aspect = SIZE.x / SIZE.y;
    let deep = directx::perspective(58.0_f32.to_radians(), aspect, 0.1, 4000.0);
    let flat = directx::orthographic(-40.0 * aspect, 40.0 * aspect, -40.0, 40.0, 0.1, 400.0);
    let mut lenses = Vec::new();
    for sample in 0..SAMPLES {
        let moved = Vec2::new(
            sample as f32 / 16.0 - 0.5,
            (sample * 7 % 16) as f32 / 16.0 - 0.5,
        );
        let moved = moved * 2.0 / SIZE;
        let (mut deep, mut flat) = (deep, flat);
        deep.z_axis.x += moved.x;
        deep.z_axis.y += moved.y;
        flat.w_axis.x += moved.x;
        flat.w_axis.y += moved.y;
        lenses.extend([deep, flat]);
    }
    lenses
}

/// A camera so far from the origin of the world, on the ground.
fn view_from(distance: f32) -> (Vec3, Mat4) {
    let eye = Vec3::new(-0.958, 0.0, 0.287) * distance + Vec3::Y * 1.3;
    let along = Vec3::new(0.576, -0.071, 0.814).normalize();
    (eye, look_to_mat4(eye, along, Vec3::Y))
}

/// Ways from the camera to things in the picture, from 2 m to [`AWAY`].
fn ways(view: Mat4) -> Vec<Vec3> {
    let turn = view.to_scale_rotation_translation().1.inverse();
    let mut ways = Vec::new();
    for distance in [2.0_f32, 10.0, 30.0, 60.0, AWAY] {
        for across in [-0.7_f32, -0.2, 0.1, 0.8] {
            let way = Vec3::new(across, across * 0.4, -1.0) * distance;
            ways.push(turn * way);
        }
    }
    ways
}

/// Where a thing is in the picture (xy), and its depth (z), worked out in 64 bits.
fn seen(view: Mat4, lens: Mat4, way: Vec3) -> Vec3 {
    let mut turn = view.as_dmat4();
    turn.w_axis = DVec4::W;
    let clip: DVec4 = lens.as_dmat4() * turn * way.as_dvec3().extend(1.0);
    (clip / clip.w).truncate().as_vec3()
}

/// How many pixels lie between two ways in the picture of a lens.
fn pixels_between(view: Mat4, lens: Mat4, first: Vec3, second: Vec3) -> f64 {
    let place = |way: Vec3| -> DVec2 {
        let mut turn: DMat4 = view.as_dmat4();
        turn.w_axis = DVec4::W;
        let clip = lens.as_dmat4() * turn * way.as_dvec3().extend(1.0);
        DVec2::new(clip.x, clip.y) / clip.w * SIZE.as_dvec2() / 2.0
    };
    place(first).distance(place(second))
}

/// What the shader gives for these places, and behind them what the old way gives. `None` without a GPU.
fn ask(camera: &CameraUniformPbr, places: &[Vec3]) -> Option<Vec<Vec3>> {
    let context = crate::pass::test_context()?;
    let (device, queue) = (&context.device, &context.queue);
    let source = [
        ASK,
        include_str!("../shaders/place_of_depth.wgsl"),
        include_str!("../shaders/clip_of_place.wgsl"),
    ]
    .concat();
    let module = crate::shader::create_shader_module(device, &source, "Places");
    let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("ask"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    });
    let buffer = |contents: &[u8], usage| {
        device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    let asked = places.iter().chain(places);
    let asked: Vec<[f32; 4]> = asked.map(|place| place.extend(1.0).to_array()).collect();
    let kept = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
    let camera = buffer(bytemuck::bytes_of(camera), wgpu::BufferUsages::UNIFORM);
    let asked = buffer(bytemuck::cast_slice(&asked), kept);
    let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: asked.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(u32::try_from(places.len()).expect("few places"), 1, 1);
    drop(pass);
    Some(read_back(&context, encoder, &asked))
}

/// Submits the work, and returns the vectors (xyz) that the buffer holds then.
fn read_back(
    context: &crate::RenderContext,
    mut encoder: wgpu::CommandEncoder,
    from: &wgpu::Buffer,
) -> Vec<Vec3> {
    let (device, queue) = (&context.device, &context.queue);
    let read = device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: from.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(from, 0, &read, 0, from.size());
    queue.submit([encoder.finish()]);
    let slice = read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    let waited = device.poll(wgpu::PollType::wait_indefinitely());
    waited.expect("the GPU answers");
    let range = slice.get_mapped_range().expect("mapped");
    let given: &[[f32; 4]] = bytemuck::cast_slice(&range);
    let ways = given.iter().map(|way| Vec4::from_array(*way).truncate());
    ways.collect()
}

/// The largest errors of places: along the line of sight, in centimetres, and across it, in pixels.
#[derive(Debug, Default, Clone, Copy)]
struct Off {
    along: f64,
    across: f64,
}

impl Off {
    fn add(&mut self, (view, lens): (Mat4, Mat4), way: Vec3, found: Vec3) {
        let (way_64, found_64) = (way.as_dvec3(), found.as_dvec3());
        let along = (found_64 - way_64).dot(way_64.normalize()).abs() * 100.0;
        self.along = self.along.max(along);
        self.across = self.across.max(pixels_between(view, lens, way, found));
    }
}

/// The errors of the engine and of the old way, from so far from the origin. `None` without a GPU.
fn errors(distance: f32) -> Option<[Off; 2]> {
    let (eye, view) = view_from(distance);
    let mut off = [Off::default(); 2];
    for lens in lenses() {
        let places: Vec<Vec3> = ways(view).iter().map(|way| eye + *way).collect();
        let camera = CameraUniformPbr::from_matrices(view, lens, eye);
        let found = ask(&camera, &places)?;
        for (number, found) in found.into_iter().enumerate() {
            // A place is rounded to 32 bits, and that one is meant.
            let way = (places[number % places.len()].as_dvec3() - eye.as_dvec3()).as_vec3();
            off[number / places.len()].add((view, lens), way, found);
        }
    }
    Some(off)
}

/// Criterion 1: what a pixel shows is found where it is, whichever place within the pixel is looked
/// through, and however far the camera is from the origin of the world. The old way, which the same
/// errors are asked of, shows that they are seen.
#[test]
fn req_rnd_179_a_place_is_found_as_well_far_from_the_origin() {
    for distance in [0.0, 625.0, 1000.0, 10_000.0] {
        let Some([now, before]) = errors(distance) else {
            return;
        };
        eprintln!("{distance} m: now {now:?}, before {before:?}");
        assert!(now.along < 2.0, "{distance} m: {now:?}");
        assert!(now.across < 0.001, "{distance} m: {now:?}");
        assert!(
            distance < 625.0 || before.along > 10.0,
            "{distance} m: {before:?}"
        );
    }
}

/// Criterion 1, for a ray through a pixel: that of the sky and of the air.
#[test]
fn req_rnd_179_a_ray_is_the_same_far_from_the_origin() {
    for distance in [0.0, 625.0, 1000.0, 10_000.0] {
        let (_, view) = view_from(distance);
        let mut off = 0.0_f64;
        for lens in lenses() {
            let matrix = way_from_picture(view, lens);
            for way in ways(view) {
                let found = matrix.project_point3(seen(view, lens, way));
                off = off.max(pixels_between(view, lens, way, found));
            }
        }
        eprintln!("{distance} m: {off:.5} pixels");
        assert!(off < 0.001, "{distance} m: {off} pixels");
    }
}
