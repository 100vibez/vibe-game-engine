//! Paced cache timing of known-mesh list edits and streaming new raster assets.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use glam::{Mat4, Vec3};
use vibe_assets::{AssetNames, Assets, Handle, MeshInModel, MeshPart, Model, ModelNode};
use vibe_core::{ecs::Entity, Transform};
use vibe_renderer::{
    rays::{RayCacheStats, RayPreference, RayShadowDenoiser},
    Material, Mesh,
};

use super::super::timing::{block_marker, now_ms};
use super::{Carried, Harness};

const PERIOD: Duration = Duration::from_nanos(16_666_667);
const WARM: u32 = 30;
const SAMPLES: u32 = 120;
const STREAM: usize = 1000;

struct Sample {
    stamp: u128,
    cpu: f64,
    elapsed: f64,
}

struct Measurements {
    name: &'static str,
    pending: BTreeMap<u64, Sample>,
    count: usize,
}

impl Measurements {
    fn new(h: &mut Harness, name: &'static str) -> Self {
        h.state.set_measuring(true);
        block_marker("start", name);
        Self {
            name,
            pending: BTreeMap::new(),
            count: 0,
        }
    }

    fn frame(&mut self, h: &mut Harness, step: impl FnOnce(&mut Harness), measured: bool) {
        let begin = Instant::now();
        let stamp = now_ms();
        step(h);
        let frame = h.state.frame_index();
        h.draw();
        let cpu = begin.elapsed().as_secs_f64() * 1000.0;
        assert!(
            h.state
                .graph_pipeline
                .frame_resources
                .lock()
                .expect("graph frame")
                .outputs
                .borrow()
                .ray_shadows
                .is_some(),
            "ray shadows stayed active"
        );
        h.state
            .context
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("paced frame completed");
        if measured {
            self.pending.insert(
                frame,
                Sample {
                    stamp,
                    cpu,
                    elapsed: begin.elapsed().as_secs_f64() * 1000.0,
                },
            );
        }
        self.collect(h);
        std::thread::sleep(PERIOD.saturating_sub(begin.elapsed()));
    }

    fn collect(&mut self, h: &Harness) {
        let Some(times) = h.state.frame_times() else {
            return;
        };
        let Some(sample) = self.pending.remove(&times.frame) else {
            return;
        };
        let gpu = |name| {
            times
                .passes
                .iter()
                .find(|pass| pass.name == name)
                .and_then(|pass| pass.gpu)
                .expect("GPU timestamp")
                .as_secs_f64()
                * 1000.0
        };
        let ray = gpu("ray_lamp_shadows");
        let motion = gpu("motion_vectors");
        let all: f64 = times
            .passes
            .iter()
            .map(|pass| pass.gpu.expect("GPU timestamp").as_secs_f64() * 1000.0)
            .sum();
        assert!(
            [ray, motion, all]
                .iter()
                .all(|ms| ms.is_finite() && *ms > 0.0),
            "invalid GPU timer"
        );
        println!(
            "CACHEFRAME,{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6}",
            self.name, times.frame, sample.stamp, sample.cpu, sample.elapsed, ray, motion, all
        );
        self.count += 1;
    }

    fn finish(mut self, h: &mut Harness, expected: usize) {
        for _ in 0..8 {
            if self.pending.is_empty() {
                break;
            }
            self.frame(h, |_| {}, false);
        }
        block_marker("end", self.name);
        assert!(self.pending.is_empty());
        assert_eq!(self.count, expected, "all timestamp samples collected");
    }
}

fn harness() -> Harness {
    Harness::new(
        (1920, 1080),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    )
    .expect("timing needs ray hardware")
}

fn known(churn: bool) {
    let mut h = harness();
    let mut carried = Carried::new(&mut h);
    let before = h.state.rays.stats();
    let name = if churn { "known-churn" } else { "known-static" };
    let mut timing = Measurements::new(&mut h, name);
    for i in 0..WARM + SAMPLES {
        timing.frame(
            &mut h,
            |h| {
                carried.advance(h, i, churn);
            },
            i >= WARM,
        );
    }
    let after = h.state.rays.stats();
    assert_eq!(before.blas_builds, after.blas_builds);
    assert_eq!(before.geometry_copy_bytes, after.geometry_copy_bytes);
    assert_eq!(before.coverage_packs, after.coverage_packs);
    println!("CACHESTATS,{name},{before:?},{after:?}");
    timing.finish(&mut h, SAMPLES as usize);
}

struct Arrival {
    index: usize,
    handle: Handle<Model>,
    entity: Entity,
    spawn: u64,
    raster: Option<u64>,
    admitted: bool,
}

impl Arrival {
    fn spawn(h: &mut Harness, index: usize) -> Self {
        let name = format!("cache-stream-{index}.glb");
        let handle = h.world.resource_mut::<AssetNames>().handle::<Model>(&name);
        h.world
            .resource_mut::<Assets<Model>>()
            .insert_with_id(handle.id(), model(index));
        let entity = h.world.spawn((
            Transform::from_position(Vec3::new(1000.0, 0.0, -3.0)),
            Mesh::asset(&name),
            Material::default(),
        ));
        Self {
            index,
            handle,
            entity,
            spawn: h.state.frame_index(),
            raster: None,
            admitted: false,
        }
    }

    fn observe(&mut self, h: &Harness, frame: u64) {
        if self.raster.is_none() {
            let table = h.state.objects.read().expect("raster table");
            if table
                .objects()
                .iter()
                .any(|object| object.entity == self.entity)
            {
                self.raster = Some(frame);
            }
        }
        if h.state.rays.admitted(self.entity) && !self.admitted {
            let raster = self
                .raster
                .expect("ray admission must follow raster publication");
            assert!(frame >= raster);
            println!(
                "ARRIVAL,{},{},{},{},{},{}",
                self.index,
                self.spawn,
                raster,
                frame,
                raster - self.spawn,
                frame - raster
            );
            self.admitted = true;
        }
    }
}

fn model(index: usize) -> Model {
    let shift = index as f32 * 0.0001;
    Model {
        nodes: vec![ModelNode {
            mesh_index: 0,
            transform: Mat4::IDENTITY.to_cols_array_2d(),
        }],
        meshes: vec![MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: vec![[-1.0 + shift, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
                normals: None,
                uvs: None,
                indices: Some(vec![0, 1, 2]),
                material_index: None,
            }],
        }],
        materials: Vec::new(),
        textures: Vec::new(),
        picture_settings: Default::default(),
        emissive_luminance: 1.0,
    }
}

fn retire(h: &mut Harness, active: &mut Vec<Arrival>) {
    active.retain(|arrival| {
        if !arrival.admitted {
            return true;
        }
        assert!(h.world.despawn(arrival.entity));
        assert!(h
            .world
            .resource_mut::<Assets<Model>>()
            .remove(&arrival.handle)
            .is_some());
        false
    });
}

fn stream() {
    let mut h = harness();
    let mut carried = Carried::new(&mut h);
    h.state
        .take_copies_within(crate::asset_queue::AssetBudget::default().0);
    let mut timing = Measurements::new(&mut h, "new-mesh-stream");
    for frame in 0..WARM {
        timing.frame(
            &mut h,
            |h| {
                carried.advance(h, frame, false);
            },
            false,
        );
    }
    let before = h.state.rays.stats();
    let mut peak = before;
    let mut active = Vec::new();
    let mut frames = 0;
    for index in 0..STREAM + 60 {
        if index >= STREAM && active.iter().all(|arrival: &Arrival| arrival.admitted) {
            break;
        }
        timing.frame(
            &mut h,
            |h| {
                retire(h, &mut active);
                if index < STREAM {
                    active.push(Arrival::spawn(h, index));
                }
                carried.advance(h, index as u32 + WARM, false);
            },
            true,
        );
        frames += 1;
        for arrival in &mut active {
            arrival.observe(&h, h.state.frame_index() - 1);
        }
        track_peak(&mut peak, h.state.rays.stats());
    }
    assert!(
        active.iter().all(|arrival| arrival.admitted),
        "all new meshes admitted before timeout"
    );
    retire(&mut h, &mut active);
    let after = h.state.rays.stats();
    assert_eq!(after.blas_builds - before.blas_builds, STREAM as u64);
    println!("CACHESTATS,new-mesh-stream,{before:?},{after:?},peak={peak:?}");
    timing.finish(&mut h, frames);
    h.draw();
    h.draw();
    let released = h.state.rays.stats();
    assert_eq!(released.meshes, before.meshes, "streamed meshes released");
    println!("CACHESTATS,new-mesh-stream-released,{released:?}");
}

fn track_peak(peak: &mut RayCacheStats, sample: RayCacheStats) {
    peak.meshes = peak.meshes.max(sample.meshes);
    peak.triangles = peak.triangles.max(sample.triangles);
    peak.coverage_planes = peak.coverage_planes.max(sample.coverage_planes);
    peak.storage_bytes = peak.storage_bytes.max(sample.storage_bytes);
}

#[test]
#[ignore = "paced CPU/GPU timings on physical ray hardware"]
fn measure_req_rnd_027_ray_cache_churn() {
    let block = std::env::var("VIBE_RAY_CACHE_BLOCK").unwrap_or_default();
    if block.is_empty() || block == "static" {
        known(false);
    }
    if block.is_empty() || block == "churn" {
        known(true);
    }
    if block.is_empty() || block == "stream" {
        stream();
    }
}
