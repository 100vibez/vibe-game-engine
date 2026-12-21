//! REQ-AUDIO-014, criterion 7: a box is heard once per landing, louder from higher, in 3D
//! and in 2D; and the ignored test that writes a landing and a pile as WAV files.

mod impact_common;

use impact_common::*;
use vibe_engine::physics::{Collider, LockedAxes};
use vibe_engine::prelude::*;

/// The peaks of nine landings from `height` m, each with other seeds, in order.
fn landing_peaks(height: f32) -> Vec<f32> {
    let mut peaks: Vec<f32> = (0..9)
        .map(|extra| {
            let (mut app, ..) = landing_after(height, extra);
            assert_eq!(hits(&app).len(), 1, "{height} m");
            let frames = render(&mut app, 0.5);
            peak(&frames, 0).max(peak(&frames, 1))
        })
        .collect();
    peaks.sort_by(f32::total_cmp);
    peaks
}

/// Criterion 7: a box is heard once per landing, louder from higher; with restitution it is
/// heard at each bounce above the threshold, each quieter. The seeds of a hit change how its
/// modes ring, so the peaks are compared by their medians over nine seeds.
#[test]
fn req_audio_014_a_box_is_heard_once_per_landing_and_louder_from_higher() {
    let (low, high) = (landing_peaks(0.5), landing_peaks(2.0));
    assert!(low[4] > 0.0, "{low:?}");
    assert!(high[4] >= 1.5 * low[4], "{low:?} {high:?}");

    let mut app = world();
    let floor_entity = floor(&mut app, Some(STONE));
    app.world_mut().insert(
        floor_entity,
        Collider::cuboid(50.0, 0.5, 50.0).with_restitution(0.5),
    );
    let wood = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 2.0));
    let bouncy = Collider::cuboid(0.2, 0.2, 0.2)
        .with_density(15.625)
        .with_impact_events(0.5);
    app.world_mut().insert(wood, bouncy.with_restitution(0.5));
    // It lands flat at each bounce: a box that turns also hits on its edges.
    let flat = LockedAxes {
        rotation_x: true,
        rotation_y: true,
        rotation_z: true,
        ..Default::default()
    };
    app.world_mut().insert(wood, flat);
    load(&mut app);
    run(&mut app, 240);
    let levels: Vec<f32> = hits(&app)
        .iter()
        .map(vibe_engine::ImpactHit::level)
        .collect();
    assert!(levels.len() >= 2, "{levels:?}");
    assert!(
        levels.windows(2).all(|pair| pair[1] < pair[0]),
        "{levels:?}"
    );
}

/// Criterion 7: two boxes that land in the same step are two hits, and the floor sounds in
/// each.
#[test]
fn req_audio_014_two_boxes_on_one_floor_are_two_hits() {
    let mut app = world();
    let floor = floor(&mut app, Some(STONE));
    falling_box(&mut app, Some(WOOD), (0.4, 1.0), (-1.0, 1.0));
    falling_box(&mut app, Some(WOOD), (0.4, 1.0), (1.0, 1.0));
    load(&mut app);
    run(&mut app, 120);
    let hits = hits(&app);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].step, hits[1].step);
    assert!(hits.iter().all(|hit| voice_of(hit, floor).is_some()));
}

/// Criterion 7: two balls of the 2D physics that land on a floor in the same step are two
/// hits, and the floor sounds in each; the point (x, y) is heard at (x, y, 0).
#[cfg(feature = "physics-2d")]
#[test]
fn req_audio_014_a_2d_ball_is_heard_once_per_landing() {
    use vibe_physics_2d::{Collider, RigidBodyType};

    let mut app = world();
    app.add_plugin(vibe_physics_2d::PhysicsPlugin);
    let floor = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(20.0, 0.5),
        Surface::new(STONE),
    ));
    let density = 1.0 / (std::f32::consts::PI * 0.04);
    for x in [-1.0, 1.0] {
        let ball = Collider::circle(0.2).with_density(density);
        app.world_mut().spawn((
            Transform::from_xyz(x, 1.2, 0.0),
            RigidBodyType::Dynamic,
            ball.with_impact_events(0.5),
            Surface::new(WOOD),
        ));
    }
    load(&mut app);
    run(&mut app, 120);
    let hits = hits(&app);
    assert_eq!(hits.len(), 2, "one landing each: {hits:?}");
    assert_eq!(hits[0].step, hits[1].step);
    for (hit, x) in hits.iter().zip([-1.0, 1.0]) {
        assert_eq!(hit.voices.len(), 2);
        assert!(voice_of(hit, floor).is_some());
        assert_eq!(hit.point.z, 0.0);
        assert!((hit.point.x - x).abs() < 0.05, "{hit:?}");
    }
}

/// Writes the landing of criterion 7 and the pile of criterion 11 to `target/impacts/` of the
/// workspace, as they are mixed frame by frame, to listen to. No device is needed:
///
/// cargo test -p vibe-engine --test impact_landings -- --ignored
#[test]
#[ignore = "writes WAV files to listen to; run by hand"]
fn req_audio_014_a_box_and_a_pile_are_written_as_wav_files() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/impacts");
    std::fs::create_dir_all(&dir).expect("the folder of the impacts");
    let mut app = world();
    floor(&mut app, Some(STONE));
    falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    load(&mut app);
    let samples = record(&mut app, 120);
    std::fs::write(dir.join("box.wav"), wav(&samples)).expect("the WAV file");

    let mut app = world();
    floor(&mut app, Some(STONE));
    pile(&mut app);
    load(&mut app);
    let samples = record(&mut app, 240);
    std::fs::write(dir.join("pile.wav"), wav(&samples)).expect("the WAV file");
}

/// Runs `count` frames of one step and mixes each frame's length after it. Before the first
/// hit opens the output, a frame is silence.
fn record(app: &mut App, count: u32) -> Vec<[f32; 2]> {
    let seconds = step_of(app).as_secs_f32();
    let length = (RATE as f32 * seconds) as usize;
    let mut samples = Vec::new();
    for _ in 0..count {
        run(app, 1);
        let mut frame = render(app, seconds);
        frame.resize(length, [0.0; 2]);
        samples.extend(frame);
    }
    samples
}

/// A WAV file of two channels of 16 bits.
fn wav(samples: &[[f32; 2]]) -> Vec<u8> {
    let data = u32::try_from(samples.len() * 4).expect("a short file");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    for value in [16_u32, 1 | (2 << 16), RATE, RATE * 4, 4 | (16 << 16)] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples.iter().flatten() {
        let value = (sample.clamp(-1.0, 1.0) * 32_767.0) as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}
