//! REQ-DEMO-005, criterion 4, on the frame thread: through Start, Main menu and Start again,
//! no frame takes longer than 1/30 s, read from the entries of the frames in the trace of the
//! engine (ADR-0166, decision 6). The run has no window and draws nothing, so it times
//! the work of the frames, not the uploads to the GPU or the wait for the window; those are
//! the windowed trace on the Apple M5.
//!
//! Timing depends on the build and the machine, so the test is ignored. Run it in a release
//! build on the Linux machine:
//!
//! ```text
//! cargo test --release -p vibe-demo --test frame_limit -- --ignored --nocapture
//! ```

mod common;

use std::time::Instant;

use common::menu::*;
use common::Run;
use vibe_demo::menus::MAIN_MENU;
use vibe_demo::Mode;
use vibe_engine::prelude::*;
use vibe_engine::{FrameRecord, FrameTrace};

/// The longest interval between the entries of two frames: 1/30 s, in whole nanoseconds.
const LIMIT_NS: u64 = 1_000_000_000 / 30;

/// Runs frames until the change is over, at most ten seconds.
fn until_changed(run: &mut Run) {
    let start = Instant::now();
    while mode(run) == Mode::Loading {
        assert!(
            start.elapsed().as_secs() < 10,
            "the change is still loading"
        );
        run.frame(&[]);
    }
    run.frames(30);
}

/// The intervals that exceed the limit, with the frame that ends each.
fn excesses(records: &[FrameRecord]) -> Vec<(u64, u64, &FrameRecord)> {
    let pairs = records.windows(2);
    let intervals = pairs.map(|pair| (pair[1].entry_ns - pair[0].entry_ns, &pair[1]));
    let over = intervals.filter(|(interval, _)| *interval > LIMIT_NS);
    over.map(|(interval, record)| (record.frame, interval, record))
        .collect()
}

#[test]
#[ignore = "timing: run in a release build, see the head of the file"]
fn req_demo_005_no_frame_of_a_change_takes_longer_than_a_thirtieth_of_a_second() {
    let mut run = with_screen(Run::title());
    run.loads = false;
    run.frames(30);
    run.app.insert_resource(FrameTrace::default());
    key(&mut run, KeyCode::Enter);
    until_changed(&mut run);
    assert_eq!(mode(&run), Mode::Playing);
    key(&mut run, KeyCode::Escape);
    click(&mut run, Mode::Paused, MAIN_MENU);
    until_changed(&mut run);
    assert_eq!(mode(&run), Mode::Title);
    key(&mut run, KeyCode::Enter);
    until_changed(&mut run);
    let trace = run.app.world().resource::<FrameTrace>();
    let records = trace.records();
    let longest = records
        .windows(2)
        .map(|p| p[1].entry_ns - p[0].entry_ns)
        .max();
    println!("{} frames, the longest {longest:?} ns", records.len());
    let over = excesses(records);
    for (frame, interval, record) in &over {
        println!("frame {frame}: {interval} ns, {:?}", record.events);
    }
    assert!(over.is_empty(), "{} frames over 1/30 s", over.len());
}
