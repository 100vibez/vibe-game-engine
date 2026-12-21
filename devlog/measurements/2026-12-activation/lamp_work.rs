//! REQ-CORE-028 c4. Apply counters.patch only to a disposable export.
use super::HeadlessRenderer;
use glam::Vec3;
use std::cell::{Cell, RefCell};
use vibe_core::{ecs::Entity, Transform};
use vibe_renderer::{
    work::{CANDIDATES, LAYERS},
    Camera, DirectionalLight, LampShadows, LampUniform, Material, Mesh, PointLight, QualityTier,
    RenderConfig, SpotLight,
};
use vibe_scene::SceneDocument;

thread_local! {
    pub(super) static VISITS: RefCell<Vec<Entity>> = const { RefCell::new(Vec::new()) };
    pub(super) static READ: Cell<u128> = const { Cell::new(0) };
    static FRAME: RefCell<Counts> = RefCell::default();
}

#[derive(Default, PartialEq)]
struct Counts {
    lamps: Vec<u8>,
    lists: Vec<u32>,
    uploads: usize,
    candidates: Vec<usize>,
    draws: Vec<u64>,
}

pub(super) fn buffers(bytes: &[u8], lists: &[u32], upload: bool) {
    FRAME.with_borrow_mut(|out| {
        assert!(out.lamps.is_empty());
        out.lamps.extend(bytes);
        out.lists.extend(lists);
        if upload {
            out.uploads = bytes.len() / size_of::<LampUniform>();
        }
    });
}

fn reset() {
    VISITS.with_borrow_mut(Vec::clear);
    CANDIDATES.with_borrow_mut(Vec::clear);
    LAYERS.with_borrow_mut(Vec::clear);
    FRAME.take();
    READ.set(0);
}

fn fixture(case: &str) -> (HeadlessRenderer, Vec<(Entity, usize)>, Option<Entity>) {
    let config = RenderConfig {
        lamp_shadows: LampShadows::of(QualityTier::Low),
        ..Default::default()
    };
    let scene = SceneDocument::new("Lamp work");
    let mut renderer = HeadlessRenderer::new(scene, config, 1920, 1080).expect("GPU");
    println!("device,{case},{}", renderer.gpu());
    let world = renderer.world_mut();
    world.spawn((Transform::default(), Camera::default()));
    world.spawn((Transform::default(), DirectionalLight::default()));
    let mut wall = Transform::from_xyz(0.0, 0.0, -12.0);
    wall.scale = Vec3::new(18.0, 10.0, 0.25);
    world.spawn((wall, Mesh::cube(), Material::default()));
    let mut expected = Vec::new();
    let mut edit = None;
    for i in 0..512 {
        let switched = i % 2 == 1;
        if switched && case == "only" {
            continue;
        }
        let x = (i % 32) as f32 * 0.46 - 7.13;
        let y = (i / 32) as f32 * 0.46 - 3.45;
        let place = Transform::from_xyz(x, y, -11.0);
        let point = PointLight::new(Vec3::ONE, 1.4).with_shadows(true);
        let spot = SpotLight::new(Vec3::NEG_Z, Vec3::ONE, 1.4, 0.6).with_shadows(true);
        let pair = [world.spawn((place, point)), world.spawn((place, spot))];
        for (kind, entity) in pair.into_iter().enumerate() {
            if switched && case == "half" {
                assert!(world.set_active(entity, false));
                edit.get_or_insert(entity);
            } else {
                expected.push((entity, 2 * i + kind));
            }
        }
    }
    expected.sort_by_key(|&(entity, id)| (id % 2, entity));
    (renderer, expected, edit)
}

fn counts(expected: &[(Entity, usize)]) -> Counts {
    let mut visits = VISITS.take();
    visits.sort_unstable();
    let mut wanted: Vec<_> = expected.iter().map(|x| x.0).collect();
    wanted.sort_unstable();
    assert_eq!(visits, wanted);
    let mut frame = FRAME.take();
    assert_eq!(frame.lamps.len(), expected.len() * size_of::<LampUniform>());
    frame.candidates = CANDIDATES.take();
    let mut all = frame.candidates.clone();
    all.sort_unstable();
    assert_eq!(all, (0..expected.len()).collect::<Vec<_>>());
    frame.draws = LAYERS.take();
    assert!(frame.draws.iter().sum::<u64>() > 0);
    assert_eq!(frame.uploads, 0);
    assert!(READ.get() > 0);
    frame
}

fn describe(case: &str, expected: &[(Entity, usize)], work: &Counts) {
    let mut members = vec![0; expected.len()];
    for &index in &work.lists[16 * 9 * 24 * 2..] {
        members[index as usize] += 1;
    }
    let mut layers = 0;
    for (slot, bytes) in work
        .lamps
        .chunks_exact(size_of::<LampUniform>())
        .enumerate()
    {
        let lamp = bytemuck::pod_read_unaligned::<LampUniform>(bytes);
        let id = expected[slot].1;
        let first = lamp.color[3] as usize;
        let count = match (first, id % 2) {
            (0, _) => 0,
            (_, 0) => 6,
            _ => 1,
        };
        let start = first.saturating_sub(1);
        let draws = work.draws[start..start + count].iter().sum::<u64>();
        layers += count;
        println!(
            "lamp,{case},{slot},{id},{},{first},{count},{draws}",
            members[slot]
        );
    }
    assert_eq!(layers, work.draws.len());
}

fn record(order: usize, case: &str, frame: usize, work: &Counts) {
    let n = work.lamps.len() / size_of::<LampUniform>();
    let entries = work.lists.len() - 2 * 16 * 9 * 24;
    let layers = work.draws.len();
    let draws = work.draws.iter().sum::<u64>();
    println!(
        "frame,{order},{case},{frame},{n},{},{entries},{},{layers},{draws},{}",
        work.uploads,
        work.candidates.len(),
        READ.get()
    );
}

fn timing(renderer: &HeadlessRenderer, order: usize, case: &str, seen: &mut [bool; 300]) {
    let report = renderer.frame_times().expect("timings after warmup");
    let Some(frame) = report.frame.checked_sub(120) else {
        return;
    };
    let Some(known) = seen.get_mut(frame as usize) else {
        return;
    };
    if std::mem::replace(known, true) {
        return;
    }
    print!("gpu,{order},{case},{frame}");
    for pass in &report.passes {
        let gpu = pass.gpu.expect("timestamp").as_nanos();
        print!(",{}={}+{gpu}", pass.name, pass.cpu.as_nanos());
    }
    println!();
}

fn run(order: usize, case: &str, baseline: &mut Option<Counts>) {
    let (mut renderer, expected, edit) = fixture(case);
    reset();
    renderer.set_measuring(true);
    for _ in 0..120 {
        renderer.run(1).expect("warmup");
        reset();
    }
    let report = renderer.frame_times().expect("timings");
    let stamps = report.passes.iter().any(|pass| pass.gpu.is_some());
    let mut seen = [false; 300];
    for frame in 0..300 {
        reset();
        if stamps {
            renderer.run(1).expect("frame");
            timing(&renderer, order, case, &mut seen);
        } else {
            let passes = renderer.measure_passes().expect("serial passes");
            print!("serial,{order},{case},{frame}");
            for pass in passes {
                print!(
                    ",{}={}+{}",
                    pass.name,
                    pass.record.as_nanos(),
                    pass.total.as_nanos()
                );
            }
            println!();
        }
        let work = counts(&expected);
        if baseline.is_none() {
            describe(case, &expected, &work);
        }
        record(order, case, frame, &work);
        assert!(baseline.as_ref().is_none_or(|reference| reference == &work));
        baseline.get_or_insert(work);
    }
    if stamps {
        for _ in 0..4 {
            reset();
            renderer.run(1).expect("finish timings");
            timing(&renderer, order, case, &mut seen);
        }
        assert!(seen.iter().all(|known| *known));
    }
    if let Some(lamp) = edit {
        let world = renderer.world_mut();
        world.get_mut::<Transform>(lamp).expect("lamp").position = Vec3::ZERO;
        reset();
        renderer.run(1).expect("inactive edit");
        assert!(baseline.as_ref() == Some(&counts(&expected)));
        println!("edit,{order},unchanged");
    }
}

#[test]
#[ignore = "release measurement on a dedicated device"]
fn req_core_028_lamp_work() {
    let mut all = None;
    let mut subset = None;
    for order in 0..3 {
        for slot in 0..3 {
            let case = ["all", "half", "only"][(order + slot) % 3];
            let baseline = if case == "all" { &mut all } else { &mut subset };
            run(order, case, baseline);
        }
    }
}
