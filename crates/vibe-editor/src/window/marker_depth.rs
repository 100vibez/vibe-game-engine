//! How much of each marker of the viewport the scene hides, read from the depth of the picture
//! (REQ-EDITOR-157, ADR-0101).
//!
//! The pane draws its markers with the egui painter, before the scene is drawn. After the
//! picture, a compute pass reads the depth of the scene at five points of each marker's disc
//! into a buffer that is read back without waiting: the share of the points at which the
//! scene is nearer than the marker is how much of it is hidden, and the pane dims it from the
//! next frame on. The points are read again only when the camera, the scene, the size of the
//! picture or the markers changed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};
use uuid::Uuid;

use crate::shell::{DrawnMarker, MarkerLink};
use crate::viewport::OrbitCamera;

/// The most markers measured; the nearest ones are measured when there are more.
const MOST_MARKERS: usize = 64;
/// Where on its disc a marker is measured: its centre and four points around it, as parts of
/// its radius.
const SAMPLES: [Vec2; 5] = [
    Vec2::ZERO,
    Vec2::new(0.6, 0.0),
    Vec2::new(-0.6, 0.0),
    Vec2::new(0.0, 0.6),
    Vec2::new(0.0, -0.6),
];
/// How much nearer than a marker the scene must be to hide it, in metres, and as a part of the
/// distance: a light on a wall is not hidden by the wall.
const TOLERANCE: (f32, f32) = (0.05, 0.01);
/// The size of a value of the depth, in bytes.
const VALUE: u64 = 4;
/// The size of a point, two numbers of 32 bits, in bytes.
const POINT: u64 = 8;
/// The points that one group of the compute pass reads: its `@workgroup_size`.
const GROUP: u32 = 64;

/// What a measurement is made for: when it is the same, the last one still holds.
#[derive(PartialEq)]
struct Key {
    markers: Vec<(Uuid, [i32; 2])>,
    size: [u32; 2],
    counts: (u64, u64),
}

/// A marker that is measured, with the pixels of its points.
struct Probe {
    entity: Uuid,
    /// How far along the view it is.
    depth: f32,
    /// The pixels of its points that are in the picture.
    pixels: Vec<[u32; 2]>,
}

/// A measurement on its way back from the GPU.
struct Readback {
    buffer: wgpu::Buffer,
    ready: Arc<AtomicBool>,
    probes: Vec<Probe>,
    /// The camera that the picture was drawn from, to tell how far a point of the depth is.
    camera: CameraFrame,
}

/// The view and the projection of the picture.
#[derive(Clone, Copy)]
struct CameraFrame {
    inverse: Mat4,
    eye: Vec3,
    forward: Vec3,
    size: [u32; 2],
}

impl CameraFrame {
    fn new(camera: &OrbitCamera, size: [u32; 2]) -> (Self, Mat4) {
        let view_proj = camera.view_projection_matrix(size[0] as f32 / size[1].max(1) as f32);
        let frame = Self {
            inverse: view_proj.inverse(),
            eye: camera.position(),
            forward: camera.forward(),
            size,
        };
        (frame, view_proj)
    }

    /// How far along the view the point of the depth `depth` at `pixel` is.
    fn depth_at(&self, pixel: [u32; 2], depth: f32) -> f32 {
        let [width, height] = self.size.map(|side| side.max(1) as f32);
        let x = (pixel[0] as f32 + 0.5) / width * 2.0 - 1.0;
        let y = 1.0 - (pixel[1] as f32 + 0.5) / height * 2.0;
        let point = self.inverse.project_point3(Vec3::new(x, y, depth));
        (point - self.eye).dot(self.forward)
    }
}

/// The measurements of the markers of the viewport.
pub(super) struct MarkerDepth {
    pipeline: wgpu::ComputePipeline,
    pending: Option<Readback>,
    measured: Option<Key>,
}

impl MarkerDepth {
    /// Creates the compute pass that reads the depth at points.
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Marker Depth Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("marker_depth.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Marker Depth"),
            layout: None,
            module: &module,
            entry_point: Some("read_points"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            pipeline,
            pending: None,
            measured: None,
        }
    }

    /// Takes a measurement that came back, into `link`. Returns whether the pane has to be
    /// drawn again: the hidden parts changed, or a measurement is still on its way.
    pub(super) fn collect(&mut self, device: &wgpu::Device, link: &mut MarkerLink) -> bool {
        if link.drawn.is_empty() {
            self.measured = None;
            return !std::mem::take(&mut link.hidden).is_empty();
        }
        let Some(readback) = self.pending.as_ref() else {
            return false;
        };
        let _ = device.poll(wgpu::PollType::Poll);
        if !readback.ready.load(Ordering::Acquire) {
            return true;
        }
        let Some(readback) = self.pending.take() else {
            return false;
        };
        let hidden = readback.hidden();
        let changed = hidden != link.hidden;
        link.hidden = hidden;
        changed
    }

    /// Whether the markers of `link` are to be measured in the picture just drawn: something
    /// that they depend on changed. `changed` says whether the camera or the scene did.
    pub(super) fn wanted(
        &self,
        link: &MarkerLink,
        size: [u32; 2],
        counts: (u64, u64),
        changed: bool,
    ) -> bool {
        if link.drawn.is_empty() || self.pending.is_some() {
            return false;
        }
        changed || self.measured.as_ref() != Some(&key(link, size, counts))
    }

    /// Reads `depth`, a view of a texture of the size `size` that holds the depth of the
    /// picture drawn from `camera`, at the points of the markers, and starts to read the values
    /// back. `scale` is the pixels of the picture to a point of the pane.
    pub(super) fn measure(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (depth, size, scale): (&wgpu::TextureView, [u32; 2], f32),
        (link, camera, counts): (&MarkerLink, &OrbitCamera, (u64, u64)),
    ) {
        let (frame, view_proj) = CameraFrame::new(camera, size);
        let probes: Vec<Probe> = nearest(&link.drawn)
            .filter_map(|marker| probe(marker, (view_proj, &frame), scale))
            .collect();
        self.measured = Some(key(link, size, counts));
        let points: Vec<[u32; 2]> = probes
            .iter()
            .flat_map(|probe| probe.pixels.clone())
            .collect();
        if points.is_empty() {
            return;
        }
        let buffer = self.read(device, queue, depth, &points);
        let ready = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&ready);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                done.store(result.is_ok(), Ordering::Release);
            });
        self.pending = Some(Readback {
            buffer,
            ready,
            probes,
            camera: frame,
        });
    }
}

impl MarkerDepth {
    /// Reads `depth` at `points` into a buffer that can be mapped, once the GPU has done it.
    fn read(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        depth: &wgpu::TextureView,
        points: &[[u32; 2]],
    ) -> wgpu::Buffer {
        use wgpu::BufferUsages as Usage;
        let count = points.len() as u64;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let at = buffer(
            "Marker Points",
            count * POINT,
            Usage::STORAGE | Usage::COPY_DST,
        );
        queue.write_buffer(&at, 0, bytemuck::cast_slice(points));
        let values = buffer(
            "Marker Depths",
            count * VALUE,
            Usage::STORAGE | Usage::COPY_SRC,
        );
        let back = buffer(
            "Marker Readback",
            count * VALUE,
            Usage::COPY_DST | Usage::MAP_READ,
        );
        let group = self.bind_group(device, depth, (&at, &values));
        let label = Some("Marker Depth Encoder");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Marker Depth"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((points.len() as u32).div_ceil(GROUP), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&values, 0, &back, 0, count * VALUE);
        queue.submit([encoder.finish()]);
        back
    }
}

impl MarkerDepth {
    /// The bindings of the pass: the depth, the points and the values read.
    fn bind_group(
        &self,
        device: &wgpu::Device,
        depth: &wgpu::TextureView,
        (points, values): (&wgpu::Buffer, &wgpu::Buffer),
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Marker Depth"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: points.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: values.as_entire_binding(),
                },
            ],
        })
    }
}

impl Readback {
    /// The part of each marker that the scene hides.
    fn hidden(&self) -> HashMap<Uuid, f32> {
        let data = self.buffer.slice(..).get_mapped_range();
        let Ok(data) = data else {
            return HashMap::new();
        };
        let values: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        drop(data);
        self.buffer.unmap();
        let mut values = values.into_iter();
        let mut hidden = HashMap::new();
        for probe in &self.probes {
            let reach = probe.depth - TOLERANCE.0 - TOLERANCE.1 * probe.depth;
            let behind = probe.pixels.iter().zip(values.by_ref());
            let covered = behind
                .filter(|(pixel, depth)| {
                    *depth < 1.0 && self.camera.depth_at(**pixel, *depth) < reach
                })
                .count();
            let share = covered as f32 / probe.pixels.len() as f32;
            if share > 0.0 {
                hidden.insert(probe.entity, share);
            }
        }
        hidden
    }
}

/// What a measurement of the markers of `link` is made for.
fn key(link: &MarkerLink, size: [u32; 2], counts: (u64, u64)) -> Key {
    let markers = link.drawn.iter().map(|marker| {
        let centre = [
            marker.centre.x.round() as i32,
            marker.centre.y.round() as i32,
        ];
        (marker.entity, centre)
    });
    Key {
        markers: markers.collect(),
        size,
        counts,
    }
}

/// The markers to measure: the nearest [`MOST_MARKERS`]. The pane lists the far ones first.
fn nearest(drawn: &[DrawnMarker]) -> impl Iterator<Item = &DrawnMarker> {
    drawn.iter().rev().take(MOST_MARKERS)
}

/// The points of a marker in the picture, and how far along the view it is.
fn probe(
    marker: &DrawnMarker,
    (view_proj, frame): (Mat4, &CameraFrame),
    scale: f32,
) -> Option<Probe> {
    let clip = view_proj * marker.position.extend(1.0);
    if clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let [width, height] = frame.size.map(|side| side as f32);
    let centre = Vec2::new(
        f32::midpoint(ndc.x, 1.0) * width,
        f32::midpoint(1.0, -ndc.y) * height,
    );
    let radius = marker.radius * scale;
    let inside = |point: Vec2| {
        let fits = point.x >= 0.0 && point.y >= 0.0 && point.x < width && point.y < height;
        fits.then(|| [point.x as u32, point.y as u32])
    };
    let pixels: Vec<[u32; 2]> = SAMPLES
        .iter()
        .filter_map(|offset| inside(centre + *offset * radius))
        .collect();
    let depth = (marker.position - frame.eye).dot(frame.forward);
    (!pixels.is_empty()).then_some(Probe {
        entity: marker.entity,
        depth,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> (CameraFrame, Mat4) {
        let camera = OrbitCamera::default();
        CameraFrame::new(&camera, [640, 360])
    }

    #[test]
    fn req_editor_157_a_point_of_the_depth_is_as_far_as_the_marker_it_shows() {
        let (frame, view_proj) = frame();
        let point = frame.eye + frame.forward * 4.0 + frame.forward.cross(Vec3::Y) * 0.3;
        let marker = DrawnMarker {
            entity: Uuid::nil(),
            position: point,
            centre: egui::Pos2::ZERO,
            radius: 11.0,
        };
        let probe = probe(&marker, (view_proj, &frame), 1.0).expect("in the picture");
        assert_eq!(probe.pixels.len(), SAMPLES.len());
        assert!((probe.depth - 4.0).abs() < 1e-3, "{}", probe.depth);
        let clip = view_proj * point.extend(1.0);
        let depth = clip.z / clip.w;
        let along = frame.depth_at(probe.pixels[0], depth);
        assert!(
            (along - probe.depth).abs() < 0.05,
            "{along} and {}",
            probe.depth
        );
    }

    #[test]
    fn req_editor_157_a_marker_behind_the_camera_is_not_measured() {
        let (frame, view_proj) = frame();
        let marker = DrawnMarker {
            entity: Uuid::nil(),
            position: frame.eye - frame.forward * 3.0,
            centre: egui::Pos2::ZERO,
            radius: 11.0,
        };
        assert!(probe(&marker, (view_proj, &frame), 1.0).is_none());
    }
}
