//! One current-frame visibility ray per deferred receiver of a sized lamp.

mod pipelines;
mod targets;

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use vibe_core::ecs::Entity;
use wgpu::{Buffer, Device};

use crate::pass::{NodeContext, NodeError, PassResources};
use crate::work::{CountedDevice, CountedQueue};
use crate::LampUniform;

use super::{RasterRaySnapshot, RayBackend};
use pipelines::{Pipelines, Sources};
use targets::Targets;

/// Sample budget of the adaptive sized-lamp shadow filter.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RayShadowDenoiser {
    /// A single current-frame sample per covered receiver.
    Adaptive,
    /// Up to four current samples in potentially moving penumbrae, one elsewhere.
    #[default]
    AdaptiveFour,
}

impl RayShadowDenoiser {
    fn moving_samples(self) -> u32 {
        match self {
            Self::Adaptive => 1,
            Self::AdaptiveFour => 4,
        }
    }
}

/// Lamp selected from the current frame's lighting buffer. Everything here is refreshed each
/// frame, including the size and position of a moving or opening lamp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayLamp {
    index: u32,
    source: (Entity, bool),
    place_radius: [f32; 4],
    range: f32,
}

impl RayLamp {
    /// Stable entity of the currently traced lamp.
    #[must_use]
    pub fn entity(self) -> Entity {
        self.source.0
    }

    /// Choose the first sized lamp with ordinary maps assigned. All other lamps keep maps.
    /// `sources` follows the lamp order and gives each entity and whether it is a spot light.
    #[must_use]
    pub fn first(lamps: &[LampUniform], sources: &[(Entity, bool)]) -> Option<Self> {
        lamps
            .iter()
            .zip(sources)
            .enumerate()
            .find_map(|(index, (lamp, &source))| {
                let radius = lamp.direction[3];
                let position = Vec3::from_slice(&lamp.position[..3]);
                (lamp.color[3] > 0.0 && radius > 0.0 && radius.is_finite() && position.is_finite())
                    .then_some(Self {
                        index: index as u32,
                        source,
                        place_radius: position.extend(radius).to_array(),
                        range: lamp.position[3],
                    })
            })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    inverse_projection: [[f32; 4]; 4],
    inverse_view: [[f32; 4]; 4],
    previous_view: [[f32; 4]; 4],
    lamp: [f32; 4],
    projection: [f32; 4],
    size: [u32; 4],
    lamp_motion: [f32; 4],
    history_parameters: [f32; 4],
}

impl Frame {
    fn new(resources: &PassResources, lamp: RayLamp, history: TemporalInput) -> Self {
        let (width, height) = resources.target_size;
        let projection = resources.camera_projection;
        Self {
            inverse_projection: projection.inverse().to_cols_array_2d(),
            inverse_view: resources.camera_view.inverse().to_cols_array_2d(),
            previous_view: resources.prev_view.to_cols_array_2d(),
            lamp: lamp.place_radius,
            projection: [
                projection.y_axis.y.abs() * height as f32 * 0.5,
                f32::from(projection.w_axis.w != 0.0),
                lamp.range,
                0.0,
            ],
            size: [
                width,
                height,
                resources.frame_index as u32,
                u32::from(history.enabled),
            ],
            lamp_motion: history.lamp_motion,
            history_parameters: history.parameters,
        }
    }
}

#[derive(Default)]
struct TemporalInput {
    enabled: bool,
    lamp_motion: [f32; 4],
    parameters: [f32; 4],
}

impl TemporalInput {
    fn upload_previous(
        &mut self,
        ctx: &NodeContext<'_>,
        target: &mut Targets,
        snapshot: &RasterRaySnapshot,
        previous: Option<&History>,
    ) {
        if let Some(previous) = previous.filter(|_| self.enabled && self.parameters[0] > 0.5) {
            let (now, before) = snapshot.previous_transforms(&previous.geometry);
            target.update_previous_models(ctx.device, ctx.queue, (now, before.as_ref()));
            self.parameters[1] = 1.0;
        }
    }
}

struct History {
    frame: u64,
    lamp: RayLamp,
    geometry: RasterRaySnapshot,
    jitter: [f32; 2],
    /// Blend from ordinary maps over eight valid frames. Pending pieces may contribute
    /// through the map during this startup ramp. Cache admission never restarts it.
    blend_frames: u32,
}

impl History {
    fn input(
        &self,
        resources: &PassResources,
        lamp: RayLamp,
        geometry: &RasterRaySnapshot,
    ) -> TemporalInput {
        if self.frame.wrapping_add(1) != resources.frame_index || self.lamp.source != lamp.source {
            return TemporalInput::default();
        }
        let geometry_changed = !self.geometry.same_geometry(geometry);
        let membership_changed = !self.geometry.same_lamp_membership(geometry);
        let displacement =
            Vec3::from_slice(&lamp.place_radius) - Vec3::from_slice(&self.lamp.place_radius);
        let radius = lamp.place_radius[3];
        let radius_change = (radius - self.lamp.place_radius[3]).abs();
        // A carried lamp at 1.5 m/s moves 25 mm in a 60 Hz frame. Opening the lid, or a
        // discontinuous position change, starts a new history at once.
        let jump = displacement.length() > 0.15 || radius_change > 0.01_f32.max(radius * 0.5);
        let delta = resources.camera_view.transform_vector3(displacement);
        let current = resources.jitter_offset;
        TemporalInput {
            enabled: !jump,
            lamp_motion: delta.extend(radius_change).to_array(),
            // Projection jitter subtracts its NDC offset; convert previous-current to UV.
            parameters: [
                f32::from(geometry_changed) + f32::from(membership_changed),
                0.0,
                (current[0] - self.jitter[0]) * 0.5,
                (self.jitter[1] - current[1]) * 0.5,
            ],
        }
    }
}

#[derive(Default)]
struct State {
    pipelines: Option<Pipelines>,
    targets: Option<Targets>,
    history: Option<History>,
    notice: Option<String>,
}

/// Kept by the frame feature. Builds the inline ray pipeline only after a checked scene arrives.
pub(crate) struct RayLampShadowPass {
    fallback: Arc<Buffer>,
    sources: Sources,
    state: Mutex<State>,
}

impl RayLampShadowPass {
    pub fn new(device: &Device) -> Self {
        let fallback = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lamp shadow map fallback"),
            contents: bytemuck::cast_slice(&[u32::MAX, 0, 0, 0]),
            usage: wgpu::BufferUsages::STORAGE,
        });
        Self {
            fallback: Arc::new(fallback),
            sources: Sources::new(),
            state: Mutex::default(),
        }
    }

    pub fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        denoiser: RayShadowDenoiser,
    ) -> Result<Arc<Buffer>, NodeError> {
        let mut state = self.state.lock().expect("ray shadow state lock");
        let Some((snapshot, lamp)) = resources.ray_snapshot.as_ref().zip(resources.ray_lamp) else {
            state.history = None;
            return Ok(Arc::clone(&self.fallback));
        };
        match state.draw(ctx, resources, (snapshot, lamp), denoiser, &self.sources) {
            Ok(visibility) => {
                state.notice = None;
                Ok(visibility)
            }
            Err(error) => {
                let reason = error.to_string();
                if state.notice.as_ref() != Some(&reason) {
                    log::info!("Sized-lamp shadows use regular shadow maps: {reason}");
                    state.notice = Some(reason);
                }
                state.history = None;
                Ok(Arc::clone(&self.fallback))
            }
        }
    }
}

impl State {
    fn resize(&mut self, device: &Device, size: (u32, u32)) -> Result<(), NodeError> {
        if self
            .targets
            .as_ref()
            .is_none_or(|target| target.size != size)
        {
            self.targets = Some(Targets::new(device, size)?);
            self.history = None;
        }
        Ok(())
    }

    fn draw(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        (snapshot, lamp): (&RasterRaySnapshot, RayLamp),
        denoiser: RayShadowDenoiser,
        sources: &Sources,
    ) -> Result<Arc<Buffer>, NodeError> {
        self.resize(ctx.device, resources.target_size)?;
        let scene = snapshot
            .prepare(ctx.device, ctx.encoder, resources.submission.as_ref())
            .map_err(|error| NodeError::GpuError(error.to_string()))?;
        if scene.backend() != RayBackend::Hardware {
            return Err(NodeError::InvalidConfiguration(
                "ray queries are unavailable".into(),
            ));
        }
        let mut history = self
            .history
            .as_ref()
            .map_or_else(TemporalInput::default, |history| {
                history.input(resources, lamp, snapshot)
            });
        let blend_frames = self
            .history
            .as_ref()
            .filter(|previous| previous.lamp.source == lamp.source)
            .map_or(1, |previous| (previous.blend_frames + 1).min(8));
        let target = self.targets.as_mut().expect("shadow targets allocated");
        let pipelines = self.pipelines.get_or_insert_with(|| {
            Pipelines::new(ctx.device, ctx.queue, &scene, denoiser, sources)
        });
        history.upload_previous(ctx, target, snapshot, self.history.as_ref());
        let frame = Frame::new(resources, lamp, history);
        ctx.queue
            .upload_buffer(&target.frame, 0, bytemuck::bytes_of(&frame));
        let header = [
            lamp.index,
            target.size.0,
            target.size.1,
            (blend_frames as f32 / 8.0).to_bits(),
        ];
        ctx.queue
            .upload_buffer(&target.visibility, 0, bytemuck::cast_slice(&header));
        pipelines.draw(ctx, resources, target, &scene)?;
        target.swap_history();
        self.history = Some(History {
            frame: resources.frame_index,
            lamp,
            geometry: snapshot.clone(),
            jitter: resources.jitter_offset,
            blend_frames,
        });
        Ok(Arc::clone(&target.visibility))
    }
}
