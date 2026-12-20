//! Tests of the timeline of repeated arrivals (ADR-0140, amendment of 2026-12-20;
//! REQ-RND-080).

use bytemuck::Zeroable;

use super::*;
use crate::gi::grid::ProbeGridUniform;
use crate::gi::transition::Transition;
use crate::gi::volumes::{ProbeVolumeUniform, MAX_VOLUMES};

/// What happened in a frame of a run of the pass's decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    arrival: Arrival,
    /// Whether a transition started, and whether one is read after the frame.
    started: bool,
    copy: bool,
    following: bool,
}

/// Runs `frames` frames with scenes that arrive in `scenes` and volumes that change in
/// `volumes`, as the pass decides them: the arrivals, then the transition.
fn run(frames: u32, scenes: &[u32], volumes: &[u32]) -> Vec<Frame> {
    let mut arrivals = Arrivals::default();
    let mut transition = Transition::default();
    let before = (
        ProbeGridUniform::zeroed(),
        [ProbeVolumeUniform::zeroed(); MAX_VOLUMES],
    );
    (0..frames)
        .map(|frame| {
            let scene = scenes.contains(&frame);
            let changed = volumes.contains(&frame);
            let running = transition.copy().is_some();
            let arrival = arrivals.next_frame(scene, changed, running);
            let began = match arrival {
                Arrival::AsDecided => scene || changed,
                Arrival::Follow => false,
                Arrival::BeginOnce => true,
            };
            let started = transition.next_frame(began, Some(&before));
            Frame {
                arrival,
                started,
                copy: transition.copy().is_some(),
                following: arrivals.following(),
            }
        })
        .collect()
}

/// The frames in which the probes began anew once.
fn beginnings(seen: &[Frame]) -> Vec<u32> {
    (0u32..)
        .zip(seen)
        .filter(|(_, frame)| frame.arrival == Arrival::BeginOnce)
        .map(|(index, _)| index)
        .collect()
}

/// The first frame from `from` on that reads no transition.
fn end_of_transition(seen: &[Frame], from: u32) -> Option<u32> {
    (from..seen.len() as u32).find(|frame| !seen[*frame as usize].copy)
}

// A single change begins anew with a transition, as decided, and nothing follows it.
#[test]
fn req_rnd_080_a_single_change_stays_as_decided() {
    let seen = run(300, &[2], &[]);
    assert_eq!(seen[2].arrival, Arrival::AsDecided);
    assert!(seen[2].started);
    assert!(seen.iter().all(|frame| !frame.following));
    assert!(beginnings(&seen).is_empty());
    assert_eq!(end_of_transition(&seen, 2), Some(120));
}

// An arrival 29 frames after the one before is followed; one 30 frames after it begins
// anew as decided, and the running transition keeps its copy and its age.
#[test]
fn req_rnd_080_arrivals_29_frames_apart_follow_and_30_frames_apart_do_not() {
    let seen = run(200, &[2, 31], &[]);
    assert_eq!(seen[31].arrival, Arrival::Follow);
    assert!(seen[31].following && !seen[31].started);

    let seen = run(200, &[2, 32], &[]);
    assert_eq!(seen[32].arrival, Arrival::AsDecided);
    assert!(!seen[32].following);
    assert!(!seen[32].started, "the transition of frame 2 goes on");
    assert_eq!(end_of_transition(&seen, 2), Some(120), "with its age");
}

// After the last following arrival, the probes begin anew in its frame + 29, when no
// transition runs.
#[test]
fn req_rnd_080_the_probes_begin_anew_after_the_quiet_time() {
    let mut arrivals = Arrivals::default();
    let mut seen = Vec::new();
    for frame in 0..60 {
        seen.push(arrivals.next_frame(frame == 0 || frame == 5, false, false));
    }
    assert_eq!(seen[0], Arrival::AsDecided);
    assert_eq!(seen[5], Arrival::Follow);
    let once: Vec<usize> = (0..60).filter(|f| seen[*f] == Arrival::BeginOnce).collect();
    assert_eq!(once, vec![5 + QUIET as usize]);
    assert!(!arrivals.following());
}

// The timeline of the amendment, with arrivals in frames 2 to 132: beginnings in frames 121
// and 240, each waiting for the transition before it, and the end in frame 358.
#[test]
fn req_rnd_080_131_arrivals_follow_the_timeline_of_the_amendment() {
    let scenes: Vec<u32> = (2..=132).collect();
    let seen = run(400, &scenes, &[]);
    assert_eq!(seen[2].arrival, Arrival::AsDecided);
    assert!((3..=120).all(|f| seen[f].arrival == Arrival::Follow));
    assert_eq!(beginnings(&seen), vec![121, 240]);
    assert!((122..=132).all(|f| seen[f].arrival == Arrival::Follow));
    assert!(seen[121].started && seen[240].started);
    assert_eq!(end_of_transition(&seen, 240), Some(358));
    assert!(!seen[358].following);
}

// With arrivals that do not stop, the probes begin anew every 119 frames, and an arrival in
// the frame of a beginning is covered by it.
#[test]
fn req_rnd_080_endless_arrivals_begin_anew_every_119_frames() {
    let scenes: Vec<u32> = (2..=656).collect();
    let seen = run(900, &scenes, &[]);
    assert_eq!(beginnings(&seen), vec![121, 240, 359, 478, 597, 716]);
    assert!(seen[597].started, "the arrival of frame 597 is covered");
    assert_eq!(seen[598].arrival, Arrival::Follow);
    // After the last arrival, at most 118 frames to the beginning and 236 to the end.
    let last = beginnings(&seen)
        .last()
        .copied()
        .expect("a beginning after the arrivals");
    assert!(last - 656 <= BOUND);
    assert!(end_of_transition(&seen, last).is_some_and(|end| end - 656 <= 2 * BOUND));
}

// A change of the volumes begins anew as decided, alone or with an arrival in its frame, and
// the probes do not follow any more.
#[test]
fn req_rnd_080_a_change_of_the_volumes_begins_anew_as_decided() {
    let seen = run(100, &[2, 3, 10], &[6, 10]);
    assert_eq!(seen[3].arrival, Arrival::Follow);
    assert_eq!(seen[6].arrival, Arrival::AsDecided);
    assert!(!seen[6].following);
    assert_eq!(seen[10].arrival, Arrival::AsDecided, "within 29 frames");
    assert!(!seen[10].following);
    assert!(beginnings(&seen).is_empty());
}

// A scene without surfaces forgets the arrivals: the next one is a first arrival.
#[test]
fn req_rnd_080_a_scene_without_surfaces_forgets_the_arrivals() {
    let mut arrivals = Arrivals::default();
    assert_eq!(arrivals.next_frame(true, false, false), Arrival::AsDecided);
    assert_eq!(arrivals.next_frame(true, false, true), Arrival::Follow);
    assert!(arrivals.following());
    arrivals.forget();
    assert!(!arrivals.following());
    assert_eq!(arrivals.next_frame(true, false, false), Arrival::AsDecided);
}

// The probes cannot rest while they follow: they still have to begin anew.
#[test]
fn req_rnd_080_following_lasts_until_the_beginning_anew() {
    let scenes: Vec<u32> = (2..=10).collect();
    let seen = run(200, &scenes, &[]);
    let following: Vec<u32> = (0u32..)
        .zip(&seen)
        .filter(|(_, frame)| frame.following)
        .map(|(index, _)| index)
        .collect();
    // From the first following arrival to the frame before the beginning, which waits for
    // the transition of frame 2 to end in frame 120.
    assert_eq!(beginnings(&seen), vec![121]);
    assert_eq!(following, (3..121).collect::<Vec<u32>>());
}

// Arrivals in every frame without a transition begin anew in the frame in which 118 frames
// passed since the last beginning, not one later.
#[test]
fn req_rnd_080_the_bound_is_118_frames_when_no_transition_runs() {
    let mut arrivals = Arrivals::default();
    let once: Vec<u32> = (0..300)
        .filter(|_| arrivals.next_frame(true, false, false) == Arrival::BeginOnce)
        .collect();
    assert_eq!(once, vec![BOUND, 2 * BOUND]);
}
