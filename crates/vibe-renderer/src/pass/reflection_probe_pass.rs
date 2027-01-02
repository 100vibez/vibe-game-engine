//! Draws the reflection probes when the scene or the light changes, and gives the surfaces what
//! they show. See [`crate::reflection_probes`].

use std::sync::{Arc, Mutex};

use wgpu::{Buffer, Device, Queue};

use crate::objects::ObjectTable;
use crate::pbr::SurfaceShader;
use crate::reflection_probes::{
    Capture, Filter, ProbeMaps, ProbePlace, ProbesUniform, Reflections, Schedule, Work, MAX_PROBES,
};
use crate::slots::ProbeDetail;
use crate::work::{CountedDevice, CountedQueue};

use super::node::{Node, NodeContext, NodeError, PassResources};

/// Frames after the last change in which the probes are drawn once more, when light probes
/// light the scene: by then most of their light has settled.
const LATE_FRAMES: u64 = 120;

struct State {
    schedule: Schedule,
    detail: ProbeDetail,
    maps: ProbeMaps,
    capture: Capture,
    filter: Filter,
    boxes: Arc<Buffer>,
    sampler: Arc<wgpu::Sampler>,
    /// The probes that `boxes` holds.
    written: Vec<(usize, ProbePlace)>,
    /// The frame of the table of objects that was read last.
    read: u32,
    /// Lamps and sky of the last frame, which lamps had a shadow map, and the fog and the
    /// looks. The probes are drawn with the shadows of the lamps and in the air of the scene.
    light: Option<(u64, u64, Option<u64>)>,
    /// The frame in which the probes are drawn once more.
    late: Option<u64>,
}

/// Keeps the reflection probes up to date with the scene and the light.
pub struct ReflectionProbePass {
    state: Mutex<State>,
}

impl ReflectionProbePass {
    /// The pass for a frame whose surfaces are drawn with `shader`, with at most what `detail`
    /// allows.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, shader: SurfaceShader, detail: ProbeDetail) -> Self {
        let boxes = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Reflection Probes"),
            size: std::mem::size_of::<ProbesUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.upload_buffer(&boxes, 0, bytemuck::bytes_of(&ProbesUniform::of(&[])));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Reflection Probes"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let maps = ProbeMaps::new(device, 1, detail.side(0));
        let mut filter = Filter::new(device);
        filter.take(queue, maps.size());
        Self {
            state: Mutex::new(State {
                schedule: Schedule::default(),
                detail,
                maps,
                capture: Capture::new(device, queue, shader),
                filter,
                boxes: Arc::new(boxes),
                sampler: Arc::new(sampler),
                written: Vec::new(),
                read: 0,
                light: None,
                late: None,
            }),
        }
    }
}

impl State {
    /// Takes the probes of this frame, nearest the camera first, and marks them to be drawn
    /// again when something that they see has changed.
    fn update(
        &mut self,
        (device, queue): (&Device, &Queue),
        resources: &PassResources,
        table: &ObjectTable,
    ) {
        let eye = resources.camera_position;
        let mut places = resources.reflection_probes.places.to_vec();
        places.sort_by(|a, b| a.center.distance(eye).total_cmp(&b.center.distance(eye)));
        places.truncate(MAX_PROBES);
        let needed = self.schedule.place(&places);
        let asked = places.iter().map(|place| place.texels).max();
        let side = self.detail.side(asked.unwrap_or(0));
        if self.maps.cubes() < needed || self.maps.size() != side.0 {
            let cubes = needed.next_power_of_two().min(MAX_PROBES) as u32;
            self.maps = ProbeMaps::new(device, cubes, side);
            self.filter.take(queue, side.0);
            self.schedule.forget();
        }

        let air = resources.scene.as_ref().map(|scene| scene.air_version);
        let lights = (resources.scene_light.version, resources.lamp_maps_version);
        let light = Some((lights.0, lights.1, air));
        let changed = table.missed_since(&mut self.read)
            || !table.still_changes().is_empty()
            || !table.settled().is_empty()
            || table.surfaces_changed()
            || self.light != light;
        self.light = light;
        let frame = resources.frame_index;
        let settling = resources.outputs.borrow().probes.is_some();
        if changed {
            self.schedule.changed();
            self.late = settling.then_some(frame + LATE_FRAMES);
        } else if self.late.is_some_and(|late| frame >= late) {
            self.schedule.changed();
            self.late = None;
        }
    }

    /// Draws the sky and the scene into a side of the drawn cube.
    fn draw_side(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        (cube, side): (usize, u32),
        table: &ObjectTable,
    ) -> Result<(), NodeError> {
        let Some(place) = self.schedule.place_of(cube) else {
            return Ok(());
        };
        let target = self.maps.target(side as usize);
        let sky = resources.sky_view.as_deref();
        let sampler = resources.ibl_prefilter_sampler.as_deref();
        let groups = &mut *ctx.bind_groups;
        let sky = sky.zip(sampler);
        self.filter
            .draw_sky(groups, ctx.encoder, sky, (target, side));
        self.capture.draw(
            (ctx.device, ctx.queue, groups),
            ctx.encoder,
            resources,
            (&self.maps, &place, side as usize),
            table,
        )?;
        let drawn = (&self.maps, side as usize);
        self.filter.finish_side(ctx.device, ctx.encoder, drawn);
        Ok(())
    }

    /// Writes the probes that can be read, if they changed.
    fn write_boxes(&mut self, queue: &Queue) {
        let readable = self.schedule.readable();
        if readable != self.written {
            let uniform = ProbesUniform::of(&readable);
            queue.upload_buffer(&self.boxes, 0, bytemuck::bytes_of(&uniform));
            self.written = readable;
        }
    }
}

impl Node for ReflectionProbePass {
    fn name(&self) -> &str {
        "reflection_probes"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let table = resources.object_table()?;
        let mut state = self.state.lock().expect("reflection probes lock poisoned");
        state.update((ctx.device, ctx.queue), resources, &table);
        // Before the drawing, whose mirrors read the probes as they were.
        resources.outputs.borrow_mut().reflections = Some(Reflections {
            boxes: Arc::clone(&state.boxes),
            maps: Arc::clone(&state.maps.array_view),
            sampler: Arc::clone(&state.sampler),
        });
        match state.schedule.next() {
            Work::Rest => {}
            Work::Side { cube, side } => state.draw_side(ctx, resources, (cube, side), &table)?,
            Work::Filter { cube } => {
                let State { filter, maps, .. } = &mut *state;
                filter.run(ctx.device, ctx.encoder, maps, cube as u32);
            }
        }
        state.write_boxes(ctx.queue);
        Ok(())
    }
}
