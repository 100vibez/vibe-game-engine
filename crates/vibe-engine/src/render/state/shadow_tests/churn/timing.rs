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

use super::super::{
    context,
    timing::{block_marker, now_ms},
};
use super::{Carried, Harness};
use crate::asset_loading::{ModelImages, Named};
use crate::asset_uses::{AssetUses, StoresMut};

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
    ray_enabled: bool,
    pending: BTreeMap<u64, Sample>,
    count: usize,
}

impl Measurements {
    fn new(h: &mut Harness, name: &'static str, ray_enabled: bool) -> Self {
        h.state.set_measuring(true);
        block_marker("start", name);
        Self {
            name,
            ray_enabled,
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
        assert_eq!(
            h.state
                .graph_pipeline
                .frame_resources
                .lock()
                .expect("graph frame")
                .outputs
                .borrow()
                .ray_shadows
                .is_some(),
            self.ray_enabled,
            "ray shadow activation matches the block"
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
                .map(|pass| {
                    let ms = pass.gpu.expect("GPU timestamp").as_secs_f64() * 1000.0;
                    assert!(
                        ms.is_finite() && ms > 0.0,
                        "invalid GPU timestamp for {name}"
                    );
                    ms
                })
        };
        let (ray, motion) = if self.ray_enabled {
            let ray = gpu("ray_lamp_shadows");
            let motion = gpu("motion_vectors");
            assert!(
                ray.is_some() && motion.is_some(),
                "required ray and motion timestamps"
            );
            (ray, motion)
        } else {
            (None, None)
        };
        let all: f64 = times
            .passes
            .iter()
            .filter_map(|pass| Some(pass.gpu?.as_secs_f64() * 1000.0))
            .sum();
        assert!(all.is_finite() && all > 0.0, "invalid graph GPU time");
        let format = |ms: Option<f64>| ms.map_or_else(|| "NA".into(), |ms| format!("{ms:.6}"));
        println!(
            "CACHEFRAME,{},{},{},{:.6},{:.6},{},{},{:.6}",
            self.name,
            times.frame,
            sample.stamp,
            sample.cpu,
            sample.elapsed,
            format(ray),
            format(motion),
            all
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

fn harness(ray_enabled: bool) -> Harness {
    if !ray_enabled {
        let size = (1920, 1080);
        let config = vibe_renderer::RenderConfig {
            lamp_shadows: vibe_renderer::LampShadows::of(vibe_renderer::QualityTier::High),
            ..Default::default()
        };
        return Harness::with_context(size, context(size, None).expect("ordinary device"), config);
    }
    Harness::new(
        (1920, 1080),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    )
    .expect("timing needs ray hardware")
}

fn known(churn: bool, ray_enabled: bool) {
    let mut h = harness(ray_enabled);
    let mut carried = Carried::new(&mut h);
    let before = h.state.rays.stats();
    let name = match (churn, ray_enabled) {
        (true, true) => "known-churn",
        (false, true) => "known-static",
        (true, false) => "known-churn-off",
        (false, false) => "known-static-off",
    };
    let mut timing = Measurements::new(&mut h, name, ray_enabled);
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
        h.world
            .resource_mut::<AssetUses>()
            .begin(Named::Model(handle.id()));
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
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: vec![[-1.0 + shift, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
                normals: None,
                uvs: None,
                second_uvs: None,
                indices: Some(vec![0, 1, 2]),
                material_index: None,
            }],
        }],
        materials: Vec::new(),
        textures: Vec::new(),
        picture_settings: Default::default(),
        level_sizes: Vec::new(),
        emissive_luminance: 1.0,
    }
}

fn retire(h: &mut Harness, active: &mut Vec<Arrival>) {
    let before = active.len();
    active.retain(|arrival| {
        if !arrival.admitted {
            return true;
        }
        assert!(h.world.despawn(arrival.entity));
        h.world
            .resource_mut::<AssetUses>()
            .end(Named::Model(arrival.handle.id()), Duration::ZERO);
        false
    });
    let ended = before - active.len();
    if ended != 0 {
        remove_unused(h, ended);
    }
}

/// The asset-removal system's actual counter and discard path, with a zero removal wait.
/// The test world has no other streamed asset types.
fn remove_unused(h: &mut Harness, ended: usize) {
    let mut uses = h.world.remove_resource::<AssetUses>().expect("asset uses");
    let mut models = h
        .world
        .remove_resource::<Assets<Model>>()
        .expect("model store");
    let mut stores = StoresMut {
        models: &mut models,
        images: &mut Assets::default(),
        skies: &mut Assets::default(),
        fonts: &mut Assets::default(),
        sounds: &mut Assets::default(),
        streams: &mut Assets::default(),
        sheets: &mut Assets::default(),
        tiles: &mut Assets::default(),
        surfaces: &mut Assets::default(),
        descriptions: &mut Assets::default(),
        model_images: &mut ModelImages::default(),
    };
    assert_eq!(
        uses.remove_unused(Duration::ZERO, Duration::ZERO, &mut stores),
        ended
    );
    h.world.insert_resource(models);
    h.world.insert_resource(uses);
}

fn stream() {
    let mut h = harness(true);
    let mut carried = Carried::new(&mut h);
    h.world.insert_resource(AssetUses::default());
    h.state
        .take_copies_within(crate::asset_queue::AssetBudget::default().0);
    let mut timing = Measurements::new(&mut h, "new-mesh-stream", true);
    for frame in 0..WARM {
        timing.frame(
            &mut h,
            |h| {
                carried.advance(h, frame, false);
            },
            false,
        );
    }
    let mut stats = StreamStats::new(&h);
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
        stats.observe(&h);
    }
    assert!(
        active.iter().all(|arrival| arrival.admitted),
        "all new meshes admitted before timeout"
    );
    retire(&mut h, &mut active);
    stats.report(&h);
    timing.finish(&mut h, frames);
    h.draw();
    h.draw();
    stats.released(&h);
}

struct StreamStats {
    before: RayCacheStats,
    peak: RayCacheStats,
    raster_before: usize,
    raster_peak: usize,
}

impl StreamStats {
    fn new(h: &Harness) -> Self {
        let before = h.state.rays.stats();
        let raster_before = h.state.models.len();
        Self {
            before,
            peak: before,
            raster_before,
            raster_peak: raster_before,
        }
    }

    fn observe(&mut self, h: &Harness) {
        let sample = h.state.rays.stats();
        let peak = &mut self.peak;
        peak.meshes = peak.meshes.max(sample.meshes);
        peak.triangles = peak.triangles.max(sample.triangles);
        peak.coverage_planes = peak.coverage_planes.max(sample.coverage_planes);
        peak.storage_bytes = peak.storage_bytes.max(sample.storage_bytes);
        peak.blas_builds = peak.blas_builds.max(sample.blas_builds);
        peak.geometry_copy_bytes = peak.geometry_copy_bytes.max(sample.geometry_copy_bytes);
        peak.coverage_packs = peak.coverage_packs.max(sample.coverage_packs);
        self.raster_peak = self.raster_peak.max(h.state.models.len());
    }

    fn report(&self, h: &Harness) {
        let after = h.state.rays.stats();
        assert_eq!(after.blas_builds - self.before.blas_builds, STREAM as u64);
        println!(
            "CACHESTATS,new-mesh-stream,{:?},{after:?},peak={:?}",
            self.before, self.peak
        );
    }

    fn released(&self, h: &Harness) {
        let released = h.state.rays.stats();
        assert_eq!(
            released.meshes, self.before.meshes,
            "streamed meshes released"
        );
        let raster_released = h.state.models.len();
        assert_eq!(
            raster_released, self.raster_before,
            "streamed raster models released"
        );
        println!("CACHESTATS,new-mesh-stream-released,{released:?},raster_models_before={},peak={},released={raster_released}", self.raster_before, self.raster_peak);
    }
}

#[test]
#[ignore = "paced CPU/GPU timings on physical ray hardware"]
fn measure_req_rnd_027_ray_cache_churn() {
    let block = std::env::var("VIBE_RAY_CACHE_BLOCK").unwrap_or_default();
    if block.is_empty() || block == "static" {
        known(false, true);
    }
    if block.is_empty() || block == "churn" {
        known(true, true);
    }
    if block.is_empty() || block == "static-off" {
        known(false, false);
    }
    if block.is_empty() || block == "churn-off" {
        known(true, false);
    }
    if block.is_empty() || block == "stream" {
        stream();
    }
}

#[test]
fn req_rnd_027_releases_ray_mesh_alongside_raster_asset() {
    let Some(mut h) = Harness::new(
        (96, 96),
        RayPreference::Hardware,
        RayShadowDenoiser::AdaptiveFour,
    ) else {
        return;
    };
    super::super::stage(&mut h);
    h.world.insert_resource(AssetNames::default());
    h.world.insert_resource(Assets::<Model>::default());
    h.world.insert_resource(AssetUses::default());
    h.warm();
    let before = h.state.rays.stats();
    let raster_before = h.state.models.len();
    let mut arrival = Arrival::spawn(&mut h, 0);
    h.warm();
    arrival.observe(&h, h.state.frame_index() - 1);
    assert!(arrival.admitted);
    assert_eq!(h.state.models.len(), raster_before + 1);
    assert_eq!(h.state.rays.stats().meshes, before.meshes + 1);
    retire(&mut h, &mut vec![arrival]);
    h.draw();
    h.draw();
    assert_eq!(h.state.models.len(), raster_before);
    assert_eq!(h.state.rays.stats().meshes, before.meshes);
}
